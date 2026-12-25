<#
.SYNOPSIS
    Optional MacBook-like productivity utilities (QuickLook & PowerToys, zero-UAC user scope).
#>
[CmdletBinding()]
param(
    [switch]$SkipQuickLook,
    [switch]$SkipPowerToys,
    [switch]$AutostartQuickLook,
    [string]$ScoopDir = '',
    [string]$StateDir = '',
    [switch]$Restore,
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

function Resolve-ScoopDir([string]$Explicit, [string]$StatePath) {
    if ($Explicit) { return $Explicit }
    if ($env:SCOOP) { return $env:SCOOP }
    $regScoop = [Environment]::GetEnvironmentVariable('SCOOP', 'User')
    if ($regScoop) { return $regScoop }
    $cfgPath = Join-Path $StatePath 'config.json'
    if (Test-Path $cfgPath) {
        try {
            $cfg = [System.IO.File]::ReadAllText($cfgPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
            if ($cfg.scoop_dir) { return [string]$cfg.scoop_dir }
        } catch {}
    }
    return (Join-Path $env:USERPROFILE 'scoop')
}

$StateDir = Resolve-DefaultStateDir -Explicit $StateDir
$ScoopDir = Resolve-ScoopDir -Explicit $ScoopDir -StatePath $StateDir
$shimsDir = Join-Path $ScoopDir 'shims'
if ((Test-Path $shimsDir) -and (($env:PATH -split ';') -notcontains $shimsDir)) {
    $env:PATH = "$shimsDir;$env:PATH"
}

Write-Host "[04-mac-feel] QuickLook=$(-not $SkipQuickLook) | PowerToys=$(-not $SkipPowerToys) | ScoopDir=$ScoopDir" -ForegroundColor Cyan
if ($Restore) {
    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if ($DryRun) {
        Write-Host "[DRY-RUN] Would remove HKCU Run value 'QuickLook_WinLoom' (and legacy 'QuickLook_BetterAIWin')." -ForegroundColor Yellow
        exit 0
    }
    if (Test-Path $runKey) {
        Remove-ItemProperty -Path $runKey -Name 'QuickLook_WinLoom' -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $runKey -Name 'QuickLook_BetterAIWin' -ErrorAction SilentlyContinue
    }
    Write-Host "[OK] Removed QuickLook autostart entry (apps left installed)." -ForegroundColor Green
    exit 0
}
if ($DryRun) {
    Write-Host "[DRY-RUN] Would install QuickLook (Scoop extras) and Microsoft.PowerToys (winget --scope user --no-upgrade)." -ForegroundColor Yellow
    exit 0
}

if (-not $SkipQuickLook) {
    if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
        & scoop install main/git
    }
    $buckets = & scoop bucket list 2>$null
    if (-not ($buckets -match 'extras')) {
        & scoop bucket add extras
    }
    & scoop install extras/quicklook
    $qlExe = Join-Path $ScoopDir 'apps\quicklook\current\QuickLook.exe'
    if ($AutostartQuickLook -and (Test-Path $qlExe)) {
        $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
        Remove-ItemProperty -Path $runKey -Name 'QuickLook_BetterAIWin' -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $runKey -Name 'QuickLook_WinLoom' -Value "`"$qlExe`" /autorun"
    }
    if ((Test-Path $qlExe) -and -not (Get-Process -Name 'QuickLook' -ErrorAction SilentlyContinue)) {
        Start-Process -FilePath $qlExe -WindowStyle Hidden
    }
}

if (-not $SkipPowerToys) {
    $ptInstalled = (Test-Path (Join-Path $env:LOCALAPPDATA 'PowerToys\PowerToys.exe')) -or
                   (Test-Path (Join-Path $env:ProgramFiles 'PowerToys\PowerToys.exe'))
    if ($ptInstalled) {
        Write-Host "[OK] PowerToys already installed — skipping download." -ForegroundColor DarkGray
    } else {
        $wg = Get-Command winget -ErrorAction SilentlyContinue
        if ($wg) {
            & winget install --id Microsoft.PowerToys --exact --source winget --no-upgrade --scope user --silent --accept-package-agreements --accept-source-agreements --disable-interactivity
        } else {
            Write-Warning "winget not found; skipping PowerToys."
        }
    }
}

Write-Host "[OK] 04-mac-feel completed." -ForegroundColor Green
