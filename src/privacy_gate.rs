//! Dual-layer anti-leak privacy gate for WinLoom (`wloom privacy-gate`).
//!
//! Layer 1 (public generic rules): tracked files + git commit metadata for secrets/tokens,
//! real Windows user paths, private LAN IPs, personal emails.
//! Layer 2 (optional local-only denylist, gitignored): user-supplied private fingerprints.
use crate::util::*;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub rule: &'static str,
    pub snippet: String,
}

fn secret_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:sk-(?:proj-)?[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z\-_]{20,}|Bearer\s+[A-Za-z0-9._-]{24,}|-----BEGIN\s+(?:RSA|OPENSSH|EC|PRIVATE)\s+KEY-----)").unwrap()
    })
}
fn user_path_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?i)[A-Za-z]:[\\/]Users[\\/]([^\\/\s"'`<>|]+)"#).unwrap())
}
fn private_ipv4_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:192\.168\.\d{1,3}\.\d{1,3}|10\.\d{1,3}\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[0-1])\.\d{1,3}\.\d{1,3})\b").unwrap())
}
fn email_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b([A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}|[A-Za-z0-9._%+-]+@localhost)\b").unwrap())
}

const ALLOWED_USER_PLACEHOLDERS: [&str; 9] = ["<user>", "<username>", "yourname", "username", "user", "alice", "bob", "default", "public"];
const ALLOWED_EMAIL_DOMAINS: [&str; 3] = ["@users.noreply.github.com", "@example.com", "@example.org"];

pub fn is_safe_email(email: &str) -> bool {
    let low = email.trim().to_lowercase();
    ALLOWED_EMAIL_DOMAINS.iter().any(|d| low.ends_with(d))
}

fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

pub fn clean_deny_terms(list: &[String]) -> Vec<String> {
    list.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && !t.starts_with('#')).collect()
}

pub fn scan_text(text: &str, rel_path: &str, deny_terms: &[String]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    let terms: Vec<(String, usize)> = clean_deny_terms(deny_terms).into_iter().map(|t| (t.to_lowercase(), t.chars().count())).collect();

    for (idx, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let lineno = idx + 1;
        if secret_re().is_match(line) {
            findings.push(Finding { file: rel_path.to_string(), line: lineno, rule: "secret-token", snippet: take_chars(line.trim(), 120) });
        }
        for cap in user_path_re().captures_iter(line) {
            if let Some(m) = cap.get(1) {
                let seg = m.as_str().trim().to_lowercase();
                if !ALLOWED_USER_PLACEHOLDERS.contains(&seg.as_str()) {
                    findings.push(Finding { file: rel_path.to_string(), line: lineno, rule: "real-user-path", snippet: cap.get(0).map(|x| x.as_str().to_string()).unwrap_or_default() });
                }
            }
        }
        for m in private_ipv4_re().find_iter(line) {
            findings.push(Finding { file: rel_path.to_string(), line: lineno, rule: "private-lan-ip", snippet: m.as_str().to_string() });
        }
        for cap in email_re().captures_iter(line) {
            if let Some(m) = cap.get(1) {
                let addr = m.as_str();
                if !is_safe_email(addr) {
                    findings.push(Finding { file: rel_path.to_string(), line: lineno, rule: "personal-email", snippet: addr.to_string() });
                }
            }
        }
        let low = line.to_lowercase();
        for (term, tlen) in &terms {
            if low.contains(term.as_str()) {
                findings.push(Finding { file: rel_path.to_string(), line: lineno, rule: "local-denylist", snippet: format!("matched term (len={tlen})") });
            }
        }
    }
    findings
}

pub fn scan_git_commits(repo_dir: &Path, deny_terms: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let terms: Vec<(String, usize)> = clean_deny_terms(deny_terms).into_iter().map(|t| (t.to_lowercase(), t.chars().count())).collect();
    let Ok(out) = Command::new("git")
        .args(["log", "--all", "--format=%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%s%x1e"])
        .current_dir(repo_dir)
        .output()
    else {
        return findings;
    };
    if !out.status.success() {
        return findings;
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    for rec in stdout.split('\x1e') {
        let rec = rec.trim();
        if rec.is_empty() {
            continue;
        }
        let parts: Vec<&str> = rec.split('\x1f').collect();
        if parts.len() < 6 {
            continue;
        }
        let sha = parts[0];
        let an = parts[1];
        let ae = parts[2];
        let cn = parts[3];
        let ce = parts[4];
        let subj = parts[5];
        let short: String = sha.chars().take(7).collect();
        let file = format!("git:{short}");
        for (role, email) in [("author", ae), ("committer", ce)] {
            let low = email.trim().to_lowercase();
            let local_part = low.split('@').next().unwrap_or("").to_string();
            let numeric_local = !local_part.is_empty() && local_part.chars().all(|c| c.is_ascii_digit());
            if !is_safe_email(&low) || low.ends_with("@localhost") || numeric_local {
                findings.push(Finding { file: file.clone(), line: 0, rule: "unsafe-git-email", snippet: format!("{role}={email}") });
            }
        }
        let meta_blob = format!("{an} {cn} {subj}");
        if secret_re().is_match(&meta_blob) {
            findings.push(Finding { file: file.clone(), line: 0, rule: "secret-token", snippet: take_chars(subj, 80) });
        }
        let low_blob = meta_blob.to_lowercase();
        for (term, tlen) in &terms {
            if low_blob.contains(term.as_str()) {
                findings.push(Finding { file: file.clone(), line: 0, rule: "local-denylist", snippet: format!("git meta matched term (len={tlen})") });
            }
        }
    }
    findings
}

pub fn load_denylist(path: Option<&Path>) -> Vec<String> {
    let Some(p) = path else { return Vec::new() };
    let Some(text) = read_text_lossy(p) else { return Vec::new() };
    text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect()
}

pub fn list_tracked_files(repo_dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Ok(out) = Command::new("git").args(["ls-files", "-z"]).current_dir(repo_dir).output() {
        if out.status.success() {
            for raw in out.stdout.split(|b| *b == 0) {
                if raw.is_empty() {
                    continue;
                }
                let rel = String::from_utf8_lossy(raw);
                let p = repo_dir.join(rel.as_ref());
                if p.is_file() {
                    paths.push(p);
                }
            }
            return paths;
        }
    }
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.file_name().map(|n| n == ".git").unwrap_or(false) {
                    continue;
                }
                if p.is_dir() {
                    walk(&p, out);
                } else if p.is_file() {
                    out.push(p);
                }
            }
        }
    }
    walk(repo_dir, &mut paths);
    paths
}

pub fn scan_repo(repo_dir: &Path, local_denylist_path: Option<&Path>, check_git: bool) -> Vec<Finding> {
    let repo_dir = std::path::absolute(repo_dir).unwrap_or_else(|_| repo_dir.to_path_buf());
    let deny_terms = load_denylist(local_denylist_path);
    let mut findings = Vec::new();
    for fpath in list_tracked_files(&repo_dir) {
        let Ok(raw) = fs::read(&fpath) else { continue };
        let head = &raw[..raw.len().min(2048)];
        if head.contains(&0u8) {
            continue;
        }
        let rel = fpath.strip_prefix(&repo_dir).unwrap_or(&fpath).to_string_lossy().replace('\\', "/");
        let text = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').to_string();
        findings.extend(scan_text(&text, &rel, &deny_terms));
    }
    if check_git {
        findings.extend(scan_git_commits(&repo_dir, &deny_terms));
    }
    findings
}

pub fn install_pre_commit_hook(repo_dir: &Path) -> Result<PathBuf, String> {
    let hooks_dir = repo_dir.join(".git").join("hooks");
    if !hooks_dir.is_dir() {
        return Err(format!("Git hooks directory not found at {}", hooks_dir.display()));
    }
    let hook = hooks_dir.join("pre-commit");
    let script = "#!/bin/sh\n# WinLoom anti-leak privacy gate pre-commit check\nif command -v wloom >/dev/null 2>&1; then\n  wloom privacy-gate --repo . --skip-git\nelif [ -x ./target/release/wloom.exe ]; then\n  ./target/release/wloom.exe privacy-gate --repo . --skip-git\nfi\n";
    fs::write(&hook, script).map_err(|e| format!("failed to write pre-commit hook: {e}"))?;
    Ok(hook)
}

pub fn run(args: &[String]) -> i32 {
    let mut repo = ".".to_string();
    let mut denylist = String::new();
    let mut skip_git = false;
    let mut install_hook = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--repo" if i + 1 < args.len() => {
                i += 1;
                repo = args[i].clone();
            }
            "--local-denylist" if i + 1 < args.len() => {
                i += 1;
                denylist = args[i].clone();
            }
            "--skip-git" => skip_git = true,
            "--install-hook" => install_hook = true,
            _ => {}
        }
        i += 1;
    }
    let repo_dir = std::path::absolute(Path::new(&repo)).unwrap_or_else(|_| PathBuf::from(&repo));
    if install_hook {
        match install_pre_commit_hook(&repo_dir) {
            Ok(p) => println!("[OK] Installed pre-commit privacy hook at {}", p.display()),
            Err(e) => {
                eprintln!("[ERR] {e}");
                return 1;
            }
        }
    }
    let deny_path = if denylist.is_empty() { None } else { Some(std::path::absolute(Path::new(&denylist)).unwrap_or_else(|_| PathBuf::from(&denylist))) };
    let findings = scan_repo(&repo_dir, deny_path.as_deref(), !skip_git);
    if findings.is_empty() {
        println!("[OK] Privacy gate passed: 0 findings.");
        0
    } else {
        println!("[FAIL] Privacy gate found {} issue(s):", findings.len());
        for f in &findings {
            println!("  - [{}] {}:{} -> {}", f.rule, f.file, f.line, f.snippet);
        }
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_text_blocks_secrets_paths_ips_emails_and_denylist() {
        let bs = char::from(92).to_string();
        let user_dir = ["Us", "ers"].concat();
        let text = format!(
            "key sk-{}\npath D:{bs}{user_dir}{bs}john{bs}file.txt\nip 192.168.{}\nmail me{}\ntoken ACME_SECRET_TERM\n",
            "abcdefghijklmnopqrstuvwx", "1.50", "@gmail.com"
        );
        let deny = vec!["ACME_SECRET_TERM".to_string()];
        let findings = scan_text(&text, "sample.md", &deny);
        let rules: Vec<&str> = findings.iter().map(|f| f.rule).collect();
        for want in ["secret-token", "real-user-path", "private-lan-ip", "personal-email", "local-denylist"] {
            assert!(rules.contains(&want), "missing rule {want} in {rules:?}");
        }
        assert_eq!(findings.len(), 5);
        assert_eq!(findings[0].line, 1);
        assert_eq!(findings[1].snippet, format!("D:{bs}{user_dir}{bs}john"));
    }

    #[test]
    fn scan_text_allows_safe_placeholders_and_doc_ips() {
        let bs = char::from(92).to_string();
        let user_dir = ["Us", "ers"].concat();
        let text = format!("C:{bs}{user_dir}{bs}<user>{bs}workspace\n192.0.2.10\nuser@example.com\nnoreply@users.noreply.github.com\n");
        let findings = scan_text(&text, "doc.md", &[]);
        assert!(findings.is_empty(), "unexpected findings: {:?}", findings.iter().map(|f| (&f.rule, &f.snippet)).collect::<Vec<_>>());
    }

    #[test]
    fn safe_email_rules() {
        assert!(is_safe_email("noreply@users.noreply.github.com"));
        assert!(is_safe_email("a@example.org"));
        let at = "@";
        assert!(!is_safe_email(&format!("someone{at}gmail.com")));
        assert!(!is_safe_email(&format!("12345{at}localhost")));
    }

    #[test]
    fn regexes_are_case_insensitive_like_python_version() {
        let bs = char::from(92).to_string();
        let user_dir = ["us", "ers"].concat();
        let text = format!("path c:{bs}{user_dir}{bs}realname{bs}x.txt\nmail SOMEONE{}GMAIL.COM\n", "@");
        let findings = scan_text(&text, "ci.md", &[]);
        let rules: Vec<&str> = findings.iter().map(|f| f.rule).collect();
        assert!(rules.contains(&"real-user-path"), "lowercase user path must be flagged: {rules:?}");
        assert!(rules.contains(&"personal-email"), "uppercase email must be flagged: {rules:?}");
    }
}
