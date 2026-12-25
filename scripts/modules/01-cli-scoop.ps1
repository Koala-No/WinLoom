<#
.SYNOPSIS
    Install Scoop (user-space, zero-UAC) and the Golden Agent CLI suite.
.DESCRIPTION
    Dual-compatible with Windows PowerShell 5.1 and PowerShell 7.
    Installs Scoop to -ScoopDir (default: largest non-C fixed drive <Drive>:\50_APPS\scoop,
    or %USERPROFILE%\scoop on single-C-drive machines), ensures git is available before adding
    Scoop buckets, and installs rg, fd, jq, fzf, bat, 7zip.
#>
[CmdletBinding()]
param(
    [string]$ScoopDir = '',
    [string[]]$Packages = @('main/ripgrep', 'main/fd', 'main/jq', 'main/fzf', 'main/bat', 'main/7zip'),
    [string]$StateDir = '',
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

function Resolve-DefaultStateDir([string]$Explicit) {
    if ($Explicit) { return $Explicit }
    $primary = Join-Path $env:USERPROFILE '.winloom'
    $legacy = Join-Path $env:USERPROFILE '.better-ai-windows'
    if (Test-Path -LiteralPath $primary) { return $primary }
    if (Test-Path -LiteralPath $legacy) { return $legacy }
    return $primary
}

function Resolve-DefaultScoopDir {
    $fixedDrives = Get-CimInstance Win32_LogicalDisk -Filter "DriveType=3" -ErrorAction SilentlyContinue |
        Where-Object { $_.DeviceID -ne 'C:' } |
        Sort-Object FreeSpace -Descending
    if ($fixedDrives) {
        $best = @($fixedDrives)[0].DeviceID
        return "$best\50_APPS\scoop"
    }
    return (Join-Path $env:USERPROFILE 'scoop')
}

$StateDir = Resolve-DefaultStateDir -Explicit $StateDir

if (-not $ScoopDir) {
    $regScoop = [Environment]::GetEnvironmentVariable('SCOOP', 'User')
    if ($env:SCOOP) {
        $ScoopDir = $env:SCOOP
    } elseif ($regScoop) {
        $ScoopDir = $regScoop
    } else {
        $ScoopDir = Resolve-DefaultScoopDir
    }
}

Write-Host "[01-cli-scoop] Target ScoopDir: $ScoopDir" -ForegroundColor Cyan
Write-Host "[01-cli-scoop] Packages: $($Packages -join ', ')" -ForegroundColor Cyan

if ($DryRun) {
    Write-Host "[DRY-RUN] Would set SCOOP=$ScoopDir, non-interactive pager env vars, install Scoop, ensure git, and install packages." -ForegroundColor Yellow
    exit 0
}

[Environment]::SetEnvironmentVariable('SCOOP', $ScoopDir, 'User')
[Environment]::SetEnvironmentVariable('PYTHONUTF8', '1', 'User')
[Environment]::SetEnvironmentVariable('BAT_PAGING', 'never', 'User')
[Environment]::SetEnvironmentVariable('GIT_PAGER', 'cat', 'User')
[Environment]::SetEnvironmentVariable('PAGER', 'cat', 'User')
$env:SCOOP = $ScoopDir

$scoopShim = Join-Path $ScoopDir 'shims\scoop.ps1'
if (-not (Test-Path $scoopShim)) {
    Write-Host "[01-cli-scoop] Installing Scoop to $ScoopDir ..." -ForegroundColor Green
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator
    )
    $tmpInstaller = Join-Path $env:TEMP 'winloom-scoop-install.ps1'
    Invoke-RestMethod -Uri 'https://get.scoop.sh' -TimeoutSec 30 -OutFile $tmpInstaller
    try {
        if ($isAdmin) {
            & $tmpInstaller -RunAsAdmin -ScoopDir $ScoopDir
        } else {
            & $tmpInstaller -ScoopDir $ScoopDir
        }
    } finally {
        Remove-Item -Path $tmpInstaller -Force -ErrorAction SilentlyContinue
    }
} else {
    Write-Host "[01-cli-scoop] Scoop already installed at $ScoopDir" -ForegroundColor DarkGray
}

$shimsDir = Join-Path $ScoopDir 'shims'
if (($env:PATH -split ';') -notcontains $shimsDir) {
    $env:PATH = "$shimsDir;$env:PATH"
}

& scoop config aria2-enabled false | Out-Null

# Fresh Windows PCs do not ship git, which `scoop bucket add` requires. Install main/git first when missing.
if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    Write-Host "[01-cli-scoop] Git not found on PATH - installing main/git (required for Scoop buckets)..." -ForegroundColor Green
    & scoop install main/git
}

$buckets = & scoop bucket list 2>$null
if (-not ($buckets -match 'extras')) {
    & scoop bucket add extras
}

foreach ($pkg in $Packages) {
    Write-Host "[01-cli-scoop] Ensuring $pkg ..." -ForegroundColor Green
    & scoop install $pkg
}

if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
$cfgPath = Join-Path $StateDir 'config.json'
$cfg = @{}
if (Test-Path $cfgPath) {
    try {
        $raw = [System.IO.File]::ReadAllText($cfgPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
        foreach ($prop in $raw.PSObject.Properties) { $cfg[$prop.Name] = $prop.Value }
    } catch {}
}
$cfg['scoop_dir'] = $ScoopDir
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($cfgPath, (($cfg | ConvertTo-Json -Depth 4) + "`n"), $utf8NoBom)

Write-Host "[OK] 01-cli-scoop completed." -ForegroundColor Green
