#!/usr/bin/env python3
"""Dual-layer anti-leak privacy gate for Better AI Windows.

Layer 1 (public generic rules): scans tracked files and git commit metadata for
secrets/tokens, real Windows user paths, private LAN IPs, and personal emails.
Layer 2 (optional local-only denylist, gitignored): scans against user-supplied
private fingerprints before publishing to GitHub.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path
from typing import Iterable

SECRET_RE = re.compile(
    r"(?:sk-(?:proj-)?[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z\-_]{20,}|"
    r"Bearer\s+[A-Za-z0-9._-]{24,}|-----BEGIN\s+(?:RSA|OPENSSH|EC|PRIVATE)\s+KEY-----)"
)

USER_PATH_RE = re.compile(r"[A-Za-z]:[\\/]Users[\\/]([^\\/\s\"'`<>|]+)", re.IGNORECASE)
ALLOWED_USER_PLACEHOLDERS = {
    "<user>",
    "<username>",
    "yourname",
    "username",
    "user",
    "alice",
    "bob",
    "default",
    "public",
}

PRIVATE_IPV4_RE = re.compile(
    r"\b(?:192\.168\.\d{1,3}\.\d{1,3}|10\.\d{1,3}\.\d{1,3}\.\d{1,3}|"
    r"172\.(?:1[6-9]|2\d|3[0-1])\.\d{1,3}\.\d{1,3})\b"
)

EMAIL_RE = re.compile(r"\b([A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}|[A-Za-z0-9._%+-]+@localhost)\b", re.IGNORECASE)
ALLOWED_EMAIL_DOMAINS = (
    "@users.noreply.github.com",
    "@example.com",
    "@example.org",
)


def is_safe_email(email: str) -> bool:
    low = email.strip().lower()
    if any(low.endswith(dom) for dom in ALLOWED_EMAIL_DOMAINS):
        return True
    return False


def scan_text(text: str, rel_path: str, local_denylist: Iterable[str] | None = None) -> list[dict]:
    findings: list[dict] = []
    deny_terms = [t.strip() for t in (local_denylist or []) if t and t.strip() and not t.strip().startswith("#")]

    for lineno, line in enumerate(text.splitlines(), start=1):
        if SECRET_RE.search(line):
            findings.append(
                {"file": rel_path, "line": lineno, "rule": "secret-token", "snippet": line.strip()[:120]}
            )

        for m in USER_PATH_RE.finditer(line):
            user_seg = m.group(1).strip().lower()
            if user_seg not in ALLOWED_USER_PLACEHOLDERS:
                findings.append(
                    {"file": rel_path, "line": lineno, "rule": "real-user-path", "snippet": m.group(0)}
                )

        for m in PRIVATE_IPV4_RE.finditer(line):
            findings.append(
                {"file": rel_path, "line": lineno, "rule": "private-lan-ip", "snippet": m.group(0)}
            )

        for m in EMAIL_RE.finditer(line):
            addr = m.group(1)
            if not is_safe_email(addr):
                findings.append(
                    {"file": rel_path, "line": lineno, "rule": "personal-email", "snippet": addr}
                )

        low_line = line.lower()
        for term in deny_terms:
            if term.lower() in low_line:
                findings.append(
                    {"file": rel_path, "line": lineno, "rule": "local-denylist", "snippet": f"matched term (len={len(term)})"}
                )

    return findings


def scan_git_commits(repo_dir: Path, local_denylist: Iterable[str] | None = None) -> list[dict]:
    findings: list[dict] = []
    deny_terms = [t.strip() for t in (local_denylist or []) if t and t.strip() and not t.strip().startswith("#")]
    res = subprocess.run(
        ["git", "log", "--all", "--format=%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%s%x1e"],
        cwd=repo_dir,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if res.returncode != 0:
        return findings

    for rec in res.stdout.split("\x1e"):
        rec = rec.strip()
        if not rec:
            continue
        parts = rec.split("\x1f")
        if len(parts) < 6:
            continue
        sha, an, ae, cn, ce, subj = parts[:6]
        for role, email in (("author", ae), ("committer", ce)):
            low = email.strip().lower()
            local_part = low.split("@", 1)[0] if "@" in low else low
            if (
                not is_safe_email(low)
                or low.endswith("@localhost")
                or local_part.isdigit()
            ):
                findings.append(
                    {
                        "file": f"git:{sha[:7]}",
                        "line": 0,
                        "rule": "unsafe-git-email",
                        "snippet": f"{role}={email}",
                    }
                )
        meta_blob = f"{an} {cn} {subj}"
        if SECRET_RE.search(meta_blob):
            findings.append(
                {"file": f"git:{sha[:7]}", "line": 0, "rule": "secret-token", "snippet": subj[:80]}
            )
        low_blob = meta_blob.lower()
        for term in deny_terms:
            if term.lower() in low_blob:
                findings.append(
                    {"file": f"git:{sha[:7]}", "line": 0, "rule": "local-denylist", "snippet": f"git meta matched term (len={len(term)})"}
                )
    return findings


def load_denylist(path: Path | None) -> list[str]:
    if not path or not path.is_file():
        return []
    return [
        ln.strip()
        for ln in path.read_text(encoding="utf-8", errors="replace").splitlines()
        if ln.strip() and not ln.strip().startswith("#")
    ]


def list_tracked_files(repo_dir: Path) -> list[Path]:
    res = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=repo_dir,
        capture_output=True,
    )
    if res.returncode != 0:
        return [p for p in repo_dir.rglob("*") if p.is_file() and ".git" not in p.parts]
    paths: list[Path] = []
    for raw in res.stdout.split(b"\x00"):
        if not raw:
            continue
        p = repo_dir / raw.decode("utf-8", errors="replace")
        if p.is_file():
            paths.append(p)
    return paths


def scan_repo(
    repo_dir: Path,
    local_denylist_path: Path | None = None,
    check_git: bool = True,
) -> list[dict]:
    repo_dir = repo_dir.resolve()
    deny_terms = load_denylist(local_denylist_path)
    findings: list[dict] = []

    for fpath in list_tracked_files(repo_dir):
        try:
            raw = fpath.read_bytes()
        except OSError:
            continue
        if b"\x00" in raw[:2048]:
            continue
        rel = fpath.relative_to(repo_dir).as_posix()
        text = raw.decode("utf-8-sig", errors="replace")
        findings.extend(scan_text(text, rel, local_denylist=deny_terms))

    if check_git:
        findings.extend(scan_git_commits(repo_dir, local_denylist=deny_terms))

    return findings


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Scan repository for privacy leaks before publishing.")
    parser.add_argument("--repo", default=".", help="Path to git repository root.")
    parser.add_argument("--local-denylist", default="", help="Optional gitignored local denylist file.")
    parser.add_argument("--skip-git", action="store_true", help="Skip git commit metadata check.")
    args = parser.parse_args(argv)

    repo_dir = Path(args.repo).resolve()
    deny_path = Path(args.local_denylist).resolve() if args.local_denylist else None
    findings = scan_repo(repo_dir, local_denylist_path=deny_path, check_git=not args.skip_git)

    if findings:
        print(f"[FAIL] Privacy gate found {len(findings)} issue(s):")
        for f in findings:
            print(f"  - [{f['rule']}] {f['file']}:{f['line']} -> {f['snippet']}")
        return 1

    print("[OK] Privacy gate passed: 0 findings.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
