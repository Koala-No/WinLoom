<#
.SYNOPSIS
    WinLoom (经纬) — optional CLI bootstrapper (PowerShell 5.1 & 7 compatible).
.DESCRIPTION
    Resolves the Rust `wloom.exe` CLI (repo root -> target\release -> PATH; builds it with
    `cargo build --release` when Rust is installed), runs `wloom doctor`, and optionally
    dispatches selected modules. Use -Mode Developer for an independent toolchain
    preview on a new PC, or add -Tools uv,nvm -Install to install selected tools.
#>
[CmdletBinding()]
param(
    [switch]$DoctorOnly,
    [string[]]$Modules = @(),
    [switch]$DryRun,
    [ValidateSet('Standard', 'Developer')]
    [string]$Mode = 'Standard',
    [string[]]$Tools = @(),
    [switch]$Install,
    [switch]$PrintRules,
    [string]$RootMap = ''
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path

# Keep a developer preview independent of Rust, Scoop and the system setup modules.
if ($Mode -eq 'Developer') {
    if ($Modules.Count -or $DoctorOnly) {
        throw 'Run -Modules or -DoctorOnly separately in Standard mode.'
    }
    $developer = Join-Path $repoRoot 'scripts\modules\07-developer-tools.ps1'
    & $developer -Tools $Tools -Install:$Install -DryRun:$DryRun -PrintRules:$PrintRules -RootMap $RootMap
    return
}
if ($Tools.Count -or $Install -or $PrintRules -or $RootMap) {
    throw 'Use -Mode Developer with -Tools, -Install, -PrintRules or -RootMap.'
}

function Find-Wloom {
    $candidates = @(
        (Join-Path $repoRoot 'wloom.exe'),
        (Join-Path $repoRoot 'target\release\wloom.exe'),
        (Join-Path $repoRoot 'target\debug\wloom.exe'),
        (Join-Path $repoRoot 'baw.exe')
    )
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath $c) { return $c }
    }
    foreach ($name in @('wloom', 'baw')) {
        $cmd = Get-Command $name -ErrorAction SilentlyContinue
        if ($cmd -and $cmd.Source) { return $cmd.Source }
    }
    return $null
}

$wloom = Find-Wloom
if (-not $wloom) {
    $cargo = Get-Command 'cargo' -ErrorAction SilentlyContinue
    if ($cargo) {
        Write-Host '[Step 0] wloom.exe not found - building with cargo (cargo build --release)...' -ForegroundColor Yellow
        Push-Location $repoRoot
        $prevEap = $ErrorActionPreference
        $cargoCode = 1
        try {
            $ErrorActionPreference = 'Continue'
            & cargo build --release 2>&1 | ForEach-Object { Write-Host $_ }
            $cargoCode = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevEap
            Pop-Location
        }
        if ($cargoCode -ne 0) { Write-Error 'cargo build --release failed.' }
        $wloom = Find-Wloom
    }
}
if (-not $wloom) {
    Write-Warning 'wloom.exe not found and Rust/cargo is not installed.'
    Write-Host 'Option A: download wloom.exe from https://github.com/Koala-No/WinLoom/releases and place it next to bootstrap.ps1' -ForegroundColor Yellow
    Write-Host 'Option B: install Rust:  winget install --id Rustlang.Rustup --scope user --accept-package-agreements --accept-source-agreements' -ForegroundColor Cyan
    exit 1
}

Write-Host "[Step 0] WinLoom CLI: $wloom" -ForegroundColor Green
& $wloom doctor
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ($DoctorOnly -or ($Modules.Count -eq 0)) {
    Write-Host 'Preview Standard setup: .\bootstrap.ps1 -Modules cli,search,os-unlock -DryRun'
    Write-Host 'Preview Developer tools: .\bootstrap.ps1 -Mode Developer'
    Write-Host "`nTip: Hand this repository's SKILL.md to your Coding Agent (Claude Code / Antigravity / Codex / Cursor / Windsurf / Cline / DSH) for interactive setup." -ForegroundColor Cyan
    exit 0
}

$psModMap = @{
    'cli'       = 'scripts\modules\01-cli-scoop.ps1'
    'search'    = 'scripts\modules\02-search-everything.ps1'
    'os-unlock' = 'scripts\modules\03-os-unlock.ps1'
    'mac-feel'  = 'scripts\modules\04-mac-feel.ps1'
    'linux-cli' = 'scripts\modules\08-linux-cli.ps1'
    'linux-desktop' = 'scripts\modules\05-linux-desktop.ps1'
    'wsl-bridge' = 'scripts\modules\09-wsl-bridge.ps1'
    'privacy'   = 'scripts\modules\06-privacy-safe.ps1'
}

$flatModules = @()
foreach ($entry in $Modules) {
    foreach ($part in ($entry -split ',')) {
        $trimmed = $part.Trim()
        if ($trimmed) { $flatModules += $trimmed }
    }
}

foreach ($m in $flatModules) {
    if ($psModMap.ContainsKey($m)) {
        $target = Join-Path $repoRoot $psModMap[$m]
        Write-Host "`n=== Running module: $m ===" -ForegroundColor Cyan
        if ($DryRun) { & $target -DryRun } else { & $target }
    } elseif ($m -eq 'xdg') {
        if ($DryRun) { & $wloom xdg --dry-run } else { & $wloom xdg }
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } elseif ($m -eq 'zones') {
        Write-Host "`n=== Running module: zones ===" -ForegroundColor Cyan
        if ($DryRun) { & $wloom zone init --mode register-only --dry-run } else { & $wloom zone init --mode register-only }
    } elseif ($m -eq 'agent-sync') {
        Write-Host "`n=== Running module: agent-sync ===" -ForegroundColor Cyan
        if ($DryRun) { & $wloom agent-sync sync --dry-run } else { & $wloom agent-sync sync }
    } elseif ($m -eq 'self-install') {
        Write-Host "`n=== Running module: self-install ===" -ForegroundColor Cyan
        if ($DryRun) { & $wloom self-install --dry-run } else { & $wloom self-install }
    } else {
        Write-Warning "Unknown module: $m (valid: xdg, linux-cli, linux-desktop, wsl-bridge, cli, search, os-unlock, mac-feel, zones, privacy, agent-sync, self-install)"
    }
}
