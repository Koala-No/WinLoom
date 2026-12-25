[CmdletBinding()]
param(
    [ValidateSet('Auto','WinGet','Scoop')][string]$Provider = 'Auto',
    [ValidateSet('Posix','Terminal','All')][string]$Group = 'Posix',
    [string[]]$Tools = @(), [switch]$ConfigureShell, [switch]$Rollback,
    [switch]$DryRun, [string]$StateDir = ''
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\linux-common.ps1"
$StateDir = Resolve-DefaultStateDir $StateDir
$packages = [ordered]@{
    coreutils = @('Microsoft.Coreutils','main/uutils-coreutils')
    just = @('casey.just','main/just')
    tldr = @('dbrgn.tealdeer','main/tealdeer')
    eza = @('eza-community.eza','main/eza')
    zoxide = @('ajeetdsouza.zoxide','main/zoxide')
    starship = @('Starship.Starship','main/starship')
    delta = @('dandavison.delta','main/delta')
    difft = @('Wilfred.difftastic','main/difftastic')
    yazi = @('sxyazi.yazi','main/yazi')
    lazygit = @('JesseDuffield.lazygit','extras/lazygit')
    btm = @('Clement.bottom','main/bottom')
    hx = @('Helix.Helix','main/helix')
}
$posix = @('coreutils','just','tldr')
if (!$Rollback) {
    $selected = if ($Tools.Count) { $Tools -split ',' | ForEach-Object { $_.Trim() } | Select-Object -Unique }
        elseif ($Group -eq 'All') { $packages.Keys }
        elseif ($Group -eq 'Terminal') { $packages.Keys | Where-Object { $_ -notin $posix } }
        else { $posix }
    foreach ($name in $selected) {
        if (!$packages.Contains($name)) { throw "Unknown Linux CLI: $name" }
    }
    $manager = Resolve-LinuxProvider $Provider $StateDir
    foreach ($name in $selected) {
        if (Get-Command $name -CommandType Application -ErrorAction SilentlyContinue) { Write-Host "[reuse] $name"; continue }
        Install-LinuxPackage $manager $packages[$name] $DryRun
    }
}
if (!$ConfigureShell -and !$Rollback) { return }
$block = @'
# BEGIN:winloom-shell
if ([Environment]::UserInteractive -and !$env:CI -and !$env:NONINTERACTIVE -and
    ![Console]::IsOutputRedirected -and ![Console]::IsInputRedirected -and
    $Host.Name -eq 'ConsoleHost' -and !([Environment]::GetCommandLineArgs() -match '^[-/](noni.*|c(ommand)?|f(ile)?|enc.*)$')) {
    if (Get-Module PSReadLine) {
        $options = (Get-Command Set-PSReadLineOption).Parameters
        if ($options.ContainsKey('PredictionSource') -and $options.ContainsKey('PredictionViewStyle') -and $Host.UI.SupportsVirtualTerminal) {
            Set-PSReadLineOption -PredictionSource History -PredictionViewStyle ListView
        }
    }
    if (Get-Command zoxide -CommandType Application -ErrorAction SilentlyContinue) { Invoke-Expression (& zoxide init powershell | Out-String) }
    if (Get-Command starship -CommandType Application -ErrorAction SilentlyContinue) { Invoke-Expression (& starship init powershell | Out-String) }
}
# END:winloom-shell
'@
$docs = Join-Path $env:USERPROFILE 'Documents'
if ($env:USERPROFILE -eq [Environment]::GetFolderPath('UserProfile') -and $env:USERPROFILE -eq ($env:HOMEDRIVE + $env:HOMEPATH) -and [Environment]::GetFolderPath('MyDocuments')) {
    $docs = [Environment]::GetFolderPath('MyDocuments')
}
foreach ($edition in 'WindowsPowerShell','PowerShell') {
    $path = Join-Path $docs "$edition\Microsoft.PowerShell_profile.ps1"
    if ($DryRun) { Write-Host "[DRY-RUN] $path rollback=$Rollback"; continue }
    $text = ''
    $encoding = [Text.UTF8Encoding]::new($true)
    if ([IO.File]::Exists($path)) {
        $reader = [IO.StreamReader]::new($path, [Text.UTF8Encoding]::new($false,$true), $true)
        try { $text = $reader.ReadToEnd(); $encoding = $reader.CurrentEncoding } finally { $reader.Dispose() }
    }
    $pattern = '(?ms)^# BEGIN:winloom-shell\r?\n.*?^# END:winloom-shell(?:\r?\n|\z)'
    $clean = [regex]::Replace($text, $pattern, '')
    if ($clean -match '(?m)^# (BEGIN|END):winloom-shell') { throw "Incomplete managed block in $path" }
    $next = $clean
    if (!$Rollback) {
        if ($next -and !$next.EndsWith("`n")) { $next += "`r`n" }
        $next += $block + "`r`n"
    }
    if ($next -cne $text) {
        if (!$Rollback -and [IO.File]::Exists($path)) {
            $backup = Join-Path $StateDir "backups\linux-cli\$edition-$([guid]::NewGuid()).bak"
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($backup))
            [IO.File]::Copy($path,$backup)
        }
        Write-LinuxFile $path $next $encoding
    }
}
