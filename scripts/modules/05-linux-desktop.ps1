[CmdletBinding()]
param(
    [string[]]$Apps = @(), [ValidateSet('Auto','WinGet','Scoop')][string]$Provider = 'Auto',
    [switch]$Install, [switch]$Autostart, [switch]$Restore, [switch]$DryRun, [string]$StateDir = ''
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\linux-common.ps1"
$StateDir = Resolve-DefaultStateDir $StateDir
$packages = [ordered]@{
    glazewm = @('glzr-io.glazewm','extras/glazewm','glazewm.exe','GPLv3 tiling manager (recommended)')
    komorebi = @('lgug2z.komorebi','extras/komorebi','komorebi.exe','Commercial use requires a license')
    'flow-launcher' = @('FlowLauncher.FlowLauncher','extras/flow-launcher','Flow.Launcher.exe','Open-source launcher with Everything integration')
    wezterm = @('wez.wezterm','extras/wezterm','wezterm-gui.exe','Open-source terminal with multiplexing')
}
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$manifest = Join-Path $StateDir 'backups\linux-desktop.json'
$owned = @{}
if (($Restore -or ($Install -and $Autostart)) -and [IO.File]::Exists($manifest)) {
    $saved = [IO.File]::ReadAllText($manifest) | ConvertFrom-Json
    foreach ($name in $packages.Keys) {
        $key = "${name}_WinLoom"
        if ($saved.$key) { $owned[$key] = $saved.$key }
    }
}
if ($Restore) {
    foreach ($key in $owned.Keys) {
        if ($DryRun) { Write-Host "[DRY-RUN] Remove $key if unchanged"; continue }
        $entry = Get-ItemProperty -LiteralPath $runKey -ErrorAction SilentlyContinue
        if ($entry.$key -ceq $owned[$key]) { Remove-ItemProperty -LiteralPath $runKey -Name $key }
    }
    if (!$DryRun -and [IO.File]::Exists($manifest)) { [IO.File]::Delete($manifest) }
    return
}
$selected = if ($Apps.Count) { $Apps -split ',' | ForEach-Object { $_.Trim() } | Select-Object -Unique } else { $packages.Keys }
foreach ($name in $selected) {
    if (!$packages.Contains($name)) { throw "Unknown desktop app: $name" }
    Write-Host "$name - $($packages[$name][3])"
}
if (!$Install) { Write-Host 'Preview only. Specify -Apps and -Install to install.'; return }
if (!$Apps.Count) { throw 'Explicit -Apps required with -Install.' }
$manager = Resolve-LinuxProvider $Provider $StateDir
foreach ($name in $selected) {
    $package = $packages[$name]
    $app = Get-Command $package[2] -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$app) { Install-LinuxPackage $manager $package $DryRun }
    if (!$Autostart -or $DryRun) { continue }
    $app = Get-Command $package[2] -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    $path = $app.Source
    if (!$path) {
        $locations = @{
            'flow-launcher' = "$env:LOCALAPPDATA\FlowLauncher\Flow.Launcher.exe"
            wezterm = "$env:ProgramFiles\WezTerm\wezterm-gui.exe"
            glazewm = "$env:ProgramFiles\glzr.io\GlazeWM\glazewm.exe"
            komorebi = "$env:ProgramFiles\komorebi\bin\komorebi.exe"
        }
        $path = $locations[$name]
        if (![IO.File]::Exists($path)) { Write-Warning "Cannot locate $name. Reopen the terminal before enabling autostart."; continue }
    }
    $key = "${name}_WinLoom"
    if (!(Test-Path $runKey)) { New-Item -Path $runKey -Force | Out-Null }
    if ((Get-Item $runKey).GetValueNames() -contains $key) { continue }
    $owned[$key] = '"' + $path + '"'
    Write-LinuxFile $manifest ($owned | ConvertTo-Json)
    New-ItemProperty -Path $runKey -Name $key -PropertyType String -Value $owned[$key] | Out-Null
}
