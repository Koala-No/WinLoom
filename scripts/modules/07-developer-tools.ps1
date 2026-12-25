<#
.SYNOPSIS
    Preview developer tools and install only explicit selections.
#>
[CmdletBinding()]
param(
    [string[]]$Tools = @(),
    [switch]$Install,
    [switch]$DryRun,
    [switch]$PrintRules,
    [string]$RootMap = ''
)

$ErrorActionPreference = 'Stop'
$packages = [ordered]@{
    uv    = 'astral-sh.uv'
    nvm   = 'AuthorSoftware.NVMWindows'
    fnm   = 'Schniz.fnm'
    jvms  = 'ystyle/jvms v2.1.20 (portable)'
    msys2 = 'MSYS2.MSYS2'
    mise = 'jdx.mise'
    chezmoi = 'twpayne.chezmoi'
    task  = 'Task.Task'
    git   = 'Git.Git'
    rg    = 'BurntSushi.ripgrep.MSVC'
    fd    = 'sharkdp.fd'
    jq    = 'jqlang.jq'
    fzf   = 'junegunn.fzf'
    bat   = 'sharkdp.bat'
    '7z'  = '7zip.7zip'
    gh    = 'GitHub.cli'
    pwsh  = 'Microsoft.PowerShell'
}

$selected = @('uv', 'nvm', 'jvms', 'msys2', 'task')
if ($Install -and (-not $Tools.Count -or $PrintRules)) {
    throw 'Specify -Tools with -Install. Run -PrintRules separately.'
}
if ($RootMap -and -not $PrintRules) { throw '-RootMap requires -PrintRules.' }
if ($Tools.Count) {
    $selected = @($Tools -split ',' | ForEach-Object { $_.Trim().ToLowerInvariant() } | Select-Object -Unique)
}
if ($Install -and $selected -contains 'mise' -and ($selected | Where-Object { $_ -in @('nvm','fnm','jvms') })) {
    throw 'Select mise separately from nvm, fnm and jvms.'
}
foreach ($name in $selected) {
    if (-not $packages.Contains($name)) {
        throw "Unknown tool '$name'. Choose from: $($packages.Keys -join ', ')"
    }
}

$primaryState = Join-Path $env:USERPROFILE '.winloom'
$legacyState = Join-Path $env:USERPROFILE '.better-ai-windows'
$activeState = if (Test-Path -LiteralPath $primaryState) {
    $primaryState
} elseif (Test-Path -LiteralPath $legacyState) {
    $legacyState
} else {
    $primaryState
}

$jvmsExe = Join-Path $activeState 'tools\jvms\jvms.exe'
$fallbacks = @{
    uv   = @("$env:USERPROFILE\.local\bin\uv.exe")
    nvm  = @("$env:LOCALAPPDATA\Author Software\nvm\nvm.exe", "$env:APPDATA\nvm\nvm.exe")
    fnm  = @("$env:LOCALAPPDATA\fnm\fnm.exe", "$env:USERPROFILE\.cargo\bin\fnm.exe")
    jvms = @(
        (Join-Path $primaryState 'tools\jvms\jvms.exe'),
        (Join-Path $legacyState 'tools\jvms\jvms.exe')
    )
}
if ($env:NVM_HOME) { $fallbacks.nvm = @("$env:NVM_HOME\nvm.exe") + $fallbacks.nvm }

function Install-PortableJvms {
    # This release has no WinGet package. Only extract the verified executable.
    $url = 'https://github.com/ystyle/jvms/releases/download/v2.1.20/jvms_v2.1.20_amd64.zip'
    $sha256 = '2ca372f1e1c9e51739ad822116ba3971f73250da50a004f94f41b068d50a445f'
    $zip = Join-Path ([IO.Path]::GetTempPath()) ("jvms-{0}.zip" -f [guid]::NewGuid())
    $ProgressPreference = 'SilentlyContinue'
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip -TimeoutSec 120
        $stream = [IO.File]::OpenRead($zip)
        try {
            $hasher = [Security.Cryptography.SHA256]::Create()
            try {
                $actual = [BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '')
            } finally { $hasher.Dispose() }
        } finally { $stream.Dispose() }
        if ($actual -ne $sha256) {
            throw 'JVMS SHA-256 mismatch. Download discarded.'
        }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($jvmsExe)) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry('jvms.exe'), $jvmsExe, $false)
        } finally { $archive.Dispose() }
    } finally { Remove-Item -LiteralPath $zip -Force -ErrorAction SilentlyContinue }
    Write-Output "Portable JVMS: $jvmsExe (not initialized). Review 'jvms.exe init' before running as administrator."
}

function Find-DeveloperTool([string]$Name) {
    if ($Name -eq 'msys2') {
        # MSYS2 normally exposes just the active environment's bin directory.
        $shell = Get-Command msys2_shell.cmd -CommandType Application -ErrorAction SilentlyContinue
        if ($shell) { return $shell.Source }
        $roots = @()
        foreach ($dir in ($env:PATH -split ';')) {
            if ($dir.Trim('"').Replace('/', '\') -match '^(.+)\\(ucrt64|mingw64|mingw32|clang64|clangarm64|usr)\\bin\\?$') {
                $roots += $Matches[1]
            }
        }
        $roots += @($env:MSYS2_ROOT, "$env:SystemDrive\msys64")
        foreach ($root in $roots) {
            if ($root -and (Test-Path -LiteralPath "$root\msys2_shell.cmd" -PathType Leaf)) {
                return "$root\msys2_shell.cmd"
            }
        }
        return
    }
    $cmd = Get-Command $Name -CommandType Application,ExternalScript -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    foreach ($candidate in $fallbacks[$Name]) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) { return $candidate }
    }
}

if ($PrintRules) {
    $config = Join-Path $activeState 'config.json'
    if (-not $RootMap -and (Test-Path -LiteralPath $config -PathType Leaf)) {
        # Reuse the map recorded by wloom zone. Never replace a broken config.
        try {
            $saved = [IO.File]::ReadAllText($config) | ConvertFrom-Json
            if ($saved.root_map -is [string] -and $saved.root_map -and
                (Test-Path -LiteralPath $saved.root_map -PathType Leaf)) {
                $RootMap = $saved.root_map
            }
        } catch {
            Write-Warning 'Could not read the map from config.json. Continuing without it.'
        }
    }
    if ($RootMap) {
        if (-not (Test-Path -LiteralPath $RootMap -PathType Leaf)) { throw "Map not found: $RootMap" }
        $RootMap = (Get-Item -LiteralPath $RootMap).FullName
    }
    Write-Output '## Local developer tools'
    Write-Output '- Respect project tool versions, virtual environments and lockfiles first.'
    if ($RootMap) { Write-Output ('- Local resource map: `{0}`.' -f $RootMap) }
    foreach ($name in $selected) {
        $path = Find-DeveloperTool $name
        if ($path) { Write-Output ('- {0}: `{1}`' -f $name, $path) }
    }
    if (Find-DeveloperTool 'esfind.ps1') {
        Write-Output '- Search filenames with `esfind.ps1 "keyword" 20`.'
    } elseif (Find-DeveloperTool 'es') {
        Write-Output '- If Everything is running, search filenames with `es -n 20 "keyword"`.'
    }
    if (Find-DeveloperTool 'fd') { Write-Output '- Use `fd` to check filenames in the project.' }
    if (Find-DeveloperTool 'rg') { Write-Output '- Search file contents with `rg`.' }
    if ((Find-DeveloperTool 'rulesync') -or (Test-Path -LiteralPath "$env:USERPROFILE\.config\rulesync\.rulesync\rules")) {
        Write-Output '- Check the Rulesync source rules before editing generated files.'
    }
    return
}

$conflicts = @{
    mise = @('nvm', 'fnm', 'jvms')
    nvm   = @('node', 'fnm', 'volta', 'nvs')
    fnm   = @('nvm', 'volta', 'nvs')
    jvms  = @('java', 'javac')
    msys2 = @('gcc', 'clang', 'cl')
}
$environmentHints = @{ mise = @('MISE_DATA_DIR'); nvm = @('NVM_HOME', 'NVM_SYMLINK'); fnm = @('FNM_DIR'); jvms = @('JAVA_HOME') }
$missing = @()
$review = @()
foreach ($name in $selected) {
    $path = Find-DeveloperTool $name
    if ($path) {
        Write-Output "[reuse] $name -> $path"
        continue
    }
    $existing = foreach ($other in $conflicts[$name]) {
        if (Find-DeveloperTool $other) { $other }
    }
    foreach ($hint in $environmentHints[$name]) {
        if ([Environment]::GetEnvironmentVariable($hint)) { $existing = @($existing) + $hint }
    }
    if ($existing) {
        $review += $name
        Write-Output "[review] $name -> found $($existing -join ', ')"
    } else {
        $missing += $name
        Write-Output "[missing] $name -> $($packages[$name])"
    }
}
$issues = @()
if ($review.Count) { $issues += "Check existing tools first. Retry without: $($review -join ', ')" }
if ($missing -contains 'jvms' -and $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    $issues += 'Portable JVMS requires x64 PowerShell. Retry without jvms.'
}
if (@($missing -ne 'jvms').Count -gt 0) {
    $winget = Get-Command winget -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $winget) { $issues += 'WinGet is missing. Install App Installer and reopen the terminal.' }
}
if (-not $Install -or $DryRun) {
    foreach ($issue in $issues) { Write-Output "[check] $issue" }
    if ($missing.Count -and -not $issues.Count) {
        Write-Output "To install the missing tools: .\bootstrap.ps1 -Mode Developer -Tools $($missing -join ',') -Install"
    }
    return
}
if ($issues.Count) { throw ($issues -join ' ') }
foreach ($name in $missing) {
    if ($name -eq 'jvms') {
        Install-PortableJvms
        continue
    }
    # Let users choose the MSYS2 root and review the NVM installer before it changes Node.
    $options = @()
    if ($name -in @('nvm', 'msys2')) { $options = @('--interactive', '--scope', 'user') }
    & $winget.Source install --id $packages[$name] --exact --source winget --no-upgrade @options
    if ($LASTEXITCODE -ne 0) { throw "WinGet failed for $name (exit $LASTEXITCODE). No further installs." }
}
