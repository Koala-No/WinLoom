<#
.SYNOPSIS
    Better AI Windows — Optional CLI bootstrapper (PowerShell 5.1 & 7 compatible).
.DESCRIPTION
    Performs Step 0 real Python 3 verification (filtering out the Microsoft Store stub
    and empty py launcher), runs doctor.py, and optionally dispatches selected modules.
#>
[CmdletBinding()]
param(
    [switch]$DoctorOnly,
    [string[]]$Modules = @(),
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path

function Find-RealPython {
    foreach ($cmdName in @('python', 'python3', 'py')) {
        $cmd = Get-Command $cmdName -ErrorAction SilentlyContinue
        if ($cmd) {
            $src = $cmd.Source
            if ($src -and ($src -notmatch '\\Microsoft\\WindowsApps\\python')) {
                try {
                    $ver = & $src -c "import sys; print(sys.version_info.major)" 2>$null
                    if ($LASTEXITCODE -eq 0 -and ($ver -match '^3')) {
                        return $src
                    }
                } catch {}
            }
        }
    }
    return $null
}

$py = Find-RealPython
if (-not $py) {
    Write-Warning "Real Python 3 not found (Microsoft Store stub ignored)."
    Write-Host "Install Python 3 cleanly with:" -ForegroundColor Yellow
    Write-Host "  winget install --id Python.Python.3.12 --scope user --accept-package-agreements --accept-source-agreements" -ForegroundColor Cyan
    exit 1
}

Write-Host "[Step 0] Real Python detected: $py" -ForegroundColor Green
$doctorPy = Join-Path $repoRoot 'scripts\doctor.py'
& $py $doctorPy
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ($DoctorOnly -or ($Modules.Count -eq 0)) {
    Write-Host "`nTip: Hand this repository's SKILL.md to your Coding Agent (Claude Code / Antigravity / Codex / Cursor / DSH) for interactive setup." -ForegroundColor Cyan
    exit 0
}

$psModMap = @{
    'cli'       = 'scripts\modules\01-cli-scoop.ps1'
    'search'    = 'scripts\modules\02-search-everything.ps1'
    'os-unlock' = 'scripts\modules\03-os-unlock.ps1'
    'mac-feel'  = 'scripts\modules\04-mac-feel.ps1'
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
    } elseif ($m -eq 'zones') {
        $target = Join-Path $repoRoot 'scripts\modules\05-zone-tree.py'
        Write-Host "`n=== Running module: zones ===" -ForegroundColor Cyan
        if ($DryRun) { & $py $target init --mode register-only --dry-run } else { & $py $target init --mode register-only }
    } elseif ($m -eq 'agent-sync') {
        $target = Join-Path $repoRoot 'scripts\modules\07-agent-sync.py'
        Write-Host "`n=== Running module: agent-sync ===" -ForegroundColor Cyan
        if ($DryRun) { & $py $target sync --dry-run } else { & $py $target sync }
    } else {
        Write-Warning "Unknown module: $m (valid: cli, search, os-unlock, mac-feel, zones, privacy, agent-sync)"
    }
}
