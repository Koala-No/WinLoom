function Resolve-DefaultStateDir([string]$Explicit) {
    if ($Explicit) { return $Explicit }
    $primary = Join-Path $env:USERPROFILE '.winloom'
    $legacy = Join-Path $env:USERPROFILE '.better-ai-windows'
    if ((Test-Path -LiteralPath $legacy) -and !(Test-Path -LiteralPath $primary)) { return $legacy }
    return $primary
}

function Resolve-LinuxProvider($Provider, $StateDir) {
    if ($Provider -ne 'WinGet') {
        $scoop = Get-Command scoop -CommandType Application,ExternalScript -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($scoop) { return $scoop.Source }
        $config = Join-Path $StateDir 'config.json'
        $saved = if (Test-Path -LiteralPath $config) {
            ([IO.File]::ReadAllText($config) | ConvertFrom-Json).scoop_dir
        }
        foreach ($root in @($env:SCOOP, $saved, [Environment]::GetEnvironmentVariable('SCOOP','User'), (Join-Path $env:USERPROFILE 'scoop'))) {
            if (!$root) { continue }
            foreach ($file in 'shims\scoop.cmd','shims\scoop.ps1') {
                $path = Join-Path $root $file
                if (Test-Path -LiteralPath $path -PathType Leaf) { return $path }
            }
        }
    }
    if ($Provider -ne 'Scoop') {
        $winget = Get-Command winget -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($winget) { return $winget.Source }
    }
    throw "No matching package manager ($Provider). Install Scoop or WinGet first."
}

function Install-LinuxPackage($Manager, $Package, $DryRun) {
    $isWinget = [IO.Path]::GetFileNameWithoutExtension($Manager) -eq 'winget'
    if ($isWinget) {
        $options = @('install','--id',$Package[0],'--exact','--source','winget','--no-upgrade')
    } else {
        $options = @('install',$Package[1])
    }
    if ($DryRun) { Write-Host "[DRY-RUN] $Manager $options"; return }
    if (!$isWinget -and $Package[1] -like 'extras/*') {
        $buckets = & $Manager bucket list 2>$null
        if (-not ($buckets -match 'extras')) {
            if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
                & $Manager install main/git
                if (!$? -or $LASTEXITCODE -ne 0) { throw 'Failed to install main/git for Scoop extras bucket.' }
            }
            & $Manager bucket add extras
            if (!$? -or $LASTEXITCODE -ne 0) { throw 'Failed to add Scoop extras bucket.' }
        }
    }
    & $Manager @options
    if (!$? -or $LASTEXITCODE -ne 0) { throw "Package installation failed: $options" }
}

function Write-LinuxFile([string]$Path, [string]$Text, [Text.Encoding]$Encoding = [Text.UTF8Encoding]::new($false)) {
    $full = [IO.Path]::GetFullPath($Path)
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($full))
    $tmp = "$full.$([guid]::NewGuid()).tmp"
    try {
        [IO.File]::WriteAllText($tmp, $Text, $Encoding)
        if ([IO.File]::Exists($full)) { [IO.File]::Replace($tmp, $full, [NullString]::Value) }
        else { [IO.File]::Move($tmp, $full) }
    } finally {
        if ([IO.File]::Exists($tmp)) { [IO.File]::Delete($tmp) }
    }
}
