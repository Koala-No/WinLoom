<#
.SYNOPSIS
    Install Everything + es CLI for millisecond whole-PC search.
.DESCRIPTION
    Installs extras/everything and main/everything-cli via Scoop.
    Resolves ScoopDir across env, User registry hive, and config.json.
    If elevated, installs the Everything NTFS service for true USN indexing.
    If non-elevated, configures safe zero-UAC folder indexing (BOM-less INI) as immediate fallback.
#>
[CmdletBinding()]
param(
    [string]$ScoopDir = '',
    [string]$StateDir = (Join-Path $env:USERPROFILE '.better-ai-windows'),
    [switch]$Autostart,
    [switch]$Restore,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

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

$ScoopDir = Resolve-ScoopDir -Explicit $ScoopDir -StatePath $StateDir
$shimsDir = Join-Path $ScoopDir 'shims'
if ((Test-Path $shimsDir) -and (($env:PATH -split ';') -notcontains $shimsDir)) {
    $env:PATH = "$shimsDir;$env:PATH"
}

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)

Write-Host "[02-search-everything] ScoopDir=$ScoopDir | Elevated=$isAdmin" -ForegroundColor Cyan
if ($Restore) {
    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if ($DryRun) {
        Write-Host "[DRY-RUN] Would remove HKCU Run value 'Everything_BetterAIWin' (installed Everything stays intact)." -ForegroundColor Yellow
        exit 0
    }
    if (Test-Path $runKey) {
        Remove-ItemProperty -Path $runKey -Name 'Everything_BetterAIWin' -ErrorAction SilentlyContinue
    }
    Write-Host "[OK] Removed Everything autostart entry 'Everything_BetterAIWin' (app itself left installed)." -ForegroundColor Green
    exit 0
}
if ($DryRun) {
    Write-Host "[DRY-RUN] Would install extras/everything & main/everything-cli, configure indexing, and launch Everything." -ForegroundColor Yellow
    exit 0
}

$buckets = & scoop bucket list 2>$null
if (-not ($buckets -match 'extras')) {
    & scoop bucket add extras
}
& scoop install extras/everything main/everything-cli

$evDir = Join-Path $ScoopDir 'apps\everything\current'
$evExe = Join-Path $evDir 'Everything.exe'
$evIni = Join-Path $evDir 'Everything.ini'
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

# Stop running Everything before writing INI so it does not overwrite our config on exit
if (Get-Process -Name 'Everything' -ErrorAction SilentlyContinue) {
    & $evExe -exit
    Start-Sleep -Seconds 2
}
if (Test-Path $evIni) {
    $bakDir = Join-Path $StateDir 'backups\everything'
    New-Item -ItemType Directory -Path $bakDir -Force | Out-Null
    Copy-Item -Path $evIni -Destination (Join-Path $bakDir ("Everything-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.ini.bak')) -Force
}

if ($isAdmin) {
    $svc = Get-Service -Name 'Everything' -ErrorAction SilentlyContinue
    if (-not $svc) {
        & $evExe -install-service
        Start-Sleep -Seconds 2
    }
    # Write INI BEFORE starting the service: a running Everything process could overwrite it with stale config on exit
    $iniText = @(
        '[Everything]',
        'run_as_admin=0',
        'allow_admin_options=0',
        'auto_include_fixed_volumes=1',
        'auto_include_removable_volumes=0',
        'auto_include_fixed_refs_volumes=1'
    ) -join "`r`n"
    [System.IO.File]::WriteAllText($evIni, ($iniText + "`r`n"), $utf8NoBom)
    Start-Service -Name 'Everything' -ErrorAction SilentlyContinue
    Write-Host "[OK] Registered Everything NTFS service (full USN real-time index)." -ForegroundColor Green
} else {
    $folders = @($env:USERPROFILE)
    $extraDrives = Get-CimInstance Win32_LogicalDisk -Filter "DriveType=3" -ErrorAction SilentlyContinue |
        Where-Object { $_.DeviceID -ne 'C:' }
    foreach ($d in $extraDrives) { $folders += ($d.DeviceID + '\') }
    $quoted = ($folders | ForEach-Object { '"' + $_ + '"' }) -join ','
    $ones = (($folders | ForEach-Object { '1' }) -join ',')
    $iniText = @(
        '[Everything]',
        'run_as_admin=0',
        'allow_admin_options=0',
        'auto_include_fixed_volumes=0',
        'auto_include_removable_volumes=0',
        'auto_include_fixed_refs_volumes=0',
        "folders=$quoted",
        "folder_subfolders=$ones",
        "folder_monitor_changes=$ones",
        "folder_update_types=$ones"
    ) -join "`r`n"
    [System.IO.File]::WriteAllText($evIni, ($iniText + "`r`n"), $utf8NoBom)
    Write-Host "[INFO] Non-admin mode: configured zero-UAC folder indexing ($($folders -join ', '))." -ForegroundColor Yellow
    Write-Host "[INFO] Run run-admin-unlock.ps1 elevated later to upgrade to full NTFS service." -ForegroundColor Yellow
}

if ($Autostart) {
    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    Set-ItemProperty -Path $runKey -Name 'Everything_BetterAIWin' -Value "`"$evExe`" -startup"
}

Start-Process -FilePath $evExe -ArgumentList '-startup' -WindowStyle Hidden
Write-Host "[OK] 02-search-everything completed." -ForegroundColor Green
