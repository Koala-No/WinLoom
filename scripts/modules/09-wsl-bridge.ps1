[CmdletBinding()]
param(
    [string]$WslConfigPath = (Join-Path $env:USERPROFILE '.wslconfig'),
    [string]$StateDir = '', [switch]$Force, [switch]$Restore, [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\linux-common.ps1"
if (!$Restore -and !$Force -and !(Get-Command wsl.exe -CommandType Application -ErrorAction SilentlyContinue)) {
    Write-Host 'WSL is not installed. Use -Force to prepare a configuration offline.'
    return
}
$WslConfigPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($WslConfigPath)
$dir = Join-Path (Resolve-DefaultStateDir $StateDir) 'backups\wsl-bridge'
$manifest = Join-Path $dir 'manifest.json'
$settings = [ordered]@{
    wsl2 = [ordered]@{ networkingMode = 'mirrored'; dnsTunneling = 'true' }
    experimental = [ordered]@{ autoMemoryReclaim = 'gradual'; sparseVhd = 'true' }
}
if ($DryRun) {
    Write-Host "[DRY-RUN] $WslConfigPath restore=$Restore"
    if (!$Restore) { $settings | ConvertTo-Json }
    return
}
$baseline = $null
if ([IO.File]::Exists($manifest)) {
    $baseline = [IO.File]::ReadAllText($manifest) | ConvertFrom-Json
    if ($baseline.path -ne $WslConfigPath -or $baseline.existed -isnot [bool]) { throw 'Mismatched WSL backup manifest.' }
}
if ($Restore) {
    if (!$baseline) { Write-Host 'No WSL backup.'; return }
    if ($baseline.existed) { [IO.File]::Copy($baseline.backup, $WslConfigPath, $true) }
    else { [IO.File]::Delete($WslConfigPath) }
    [IO.File]::Delete($manifest)
} else {
    $exists = [IO.File]::Exists($WslConfigPath)
    $text = ''
    if ($exists) { $text = [IO.File]::ReadAllText($WslConfigPath, [Text.UTF8Encoding]::new($false,$true)) }
    $lines = [Collections.Generic.List[string]]::new()
    $section = ''
    foreach ($line in ($text -split '\r?\n')) {
        if ($line -match '^\s*\[([^\]]+)\]') { $section = $Matches[1].Trim().ToLowerInvariant() }
        if ($settings.Contains($section) -and $line -match '^\s*([^=;#]+)\s*=') {
            $key = $Matches[1].Trim()
            $matchedKey = $false
            foreach ($k in $settings[$section].Keys) {
                if ($k -ieq $key) { $matchedKey = $true; break }
            }
            if ($matchedKey) { continue }
        }
        $lines.Add($line)
    }
    foreach ($name in $settings.Keys) {
        $index = -1
        for ($i=0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -imatch "^\s*\[\s*$name\s*\]") { $index = $i }
        }
        if ($index -lt 0) { $index = $lines.Count; $lines.Add("[$name]") }
        foreach ($key in $settings[$name].Keys) {
            $index++
            $lines.Insert($index, "$key=$($settings[$name][$key])")
        }
    }
    if (!$baseline) {
        [void][IO.Directory]::CreateDirectory($dir)
        $backup = Join-Path $dir "wslconfig-$(Get-Date -Format yyyyMMdd-HHmmssfffffff).bak"
        if ($exists) { [IO.File]::Copy($WslConfigPath,$backup) }
        Write-LinuxFile $manifest (@{path=$WslConfigPath; existed=$exists; backup=$backup} | ConvertTo-Json)
    }
    Write-LinuxFile $WslConfigPath ($lines -join "`r`n")
}
Write-Host 'Run wsl --shutdown when ready to apply the changes.'
