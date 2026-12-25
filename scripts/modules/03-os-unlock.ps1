<#
.SYNOPSIS
    Unlock Windows UTF-8 profiles (PS 5.1 & PS 7), Git long/UTF-8 paths, CurrentUser RemoteSigned
    ExecutionPolicy, and generate the aggregated admin unlock script.
.DESCRIPTION
    Idempotently upserts a marked UTF-8 block (# BEGIN:winloom .. # END:winloom, automatically
    upgrading legacy # BEGIN:better-ai-windows blocks) into both PowerShell 7 and Windows PowerShell 5.1
    profiles with automatic backup and non-destructive -Rollback (or -HardRestore). Also configures
    zero-UAC Git core.longpaths=true, core.quotepath=false, and CurrentUser RemoteSigned policy.
    Generates run-admin-unlock.ps1 for elevated actions without ever bypassing UAC.
#>
[CmdletBinding()]
param(
    [string]$StateDir = '',
    [string]$ScoopDir = '',
    [switch]$IncludeNativeSudo,
    [switch]$IncludePrivacyHklm,
    [switch]$SkipGitConfig,
    [switch]$SkipExecutionPolicy,
    [switch]$Rollback,
    [switch]$HardRestore,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$repoRoot = Split-Path -Parent (Split-Path -Parent $scriptDir)
$tplPath = Join-Path $repoRoot 'templates\pwsh-utf8-profile.ps1'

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

function Remove-ManagedProfileBlock([string]$Text) {
    $patterns = @(
        ([regex]::Escape('# BEGIN:winloom') + '(?!-)' + '[\s\S]*?' + [regex]::Escape('# END:winloom') + '(?!-)'),
        ([regex]::Escape('# BEGIN:better-ai-windows') + '[\s\S]*?' + [regex]::Escape('# END:better-ai-windows'))
    )
    $current = $Text
    $found = $false
    foreach ($pat in $patterns) {
        if ($current -match $pat) {
            $current = [regex]::Replace($current, "(\r?\n)?$pat(\r?\n)?", "`r`n")
            $found = $true
        }
    }
    return @{ text = $current.Trim(); found = $found }
}

$StateDir = Resolve-DefaultStateDir -Explicit $StateDir
$backupRoot = Join-Path $StateDir 'backups\os-unlock'
$docsDir = [Environment]::GetFolderPath('MyDocuments')
$profileTargets = @(
    (Join-Path $docsDir 'PowerShell\Microsoft.PowerShell_profile.ps1'),
    (Join-Path $docsDir 'WindowsPowerShell\Microsoft.PowerShell_profile.ps1')
)
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$utf8Bom = New-Object System.Text.UTF8Encoding($true)

if ($Rollback) {
    if (-not (Test-Path $backupRoot)) {
        Write-Warning "No os-unlock backups found at $backupRoot"
        exit 1
    }
    $latest = Get-ChildItem -Path $backupRoot -Directory | Sort-Object Name | Select-Object -Last 1
    if (-not $latest) { Write-Warning "No backup folders found."; exit 1 }
    $manifestPath = Join-Path $latest.FullName 'manifest.json'
    $manifest = [System.IO.File]::ReadAllText($manifestPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    foreach ($item in $manifest.entries) {
        if ($HardRestore) {
            if ($item.existed) {
                Copy-Item -Path (Join-Path $latest.FullName $item.backup_file) -Destination $item.target -Force
            } elseif (Test-Path $item.target) {
                Remove-Item -Path $item.target -Force
            }
            continue
        }
        # Non-destructive default rollback: strip only the managed block so post-setup user profile edits survive
        if (-not (Test-Path $item.target)) { continue }
        $raw = [System.IO.File]::ReadAllText($item.target, [System.Text.Encoding]::UTF8)
        $res = Remove-ManagedProfileBlock -Text $raw
        if (-not $res.found) { continue }
        if ((-not $res.text) -and (-not $item.existed)) {
            Remove-Item -Path $item.target -Force
        } else {
            $finalText = if ($res.text) { $res.text + "`r`n" } else { '' }
            [System.IO.File]::WriteAllText($item.target, $finalText, $utf8Bom)
        }
    }
    if ($manifest.git_global -and (Get-Command git -ErrorAction SilentlyContinue)) {
        foreach ($gk in @('core.longpaths', 'core.quotepath')) {
            $prev = $manifest.git_global.$gk
            if ($null -ne $prev -and [string]$prev -ne '') {
                & git config --global $gk ([string]$prev) 2>$null
            } elseif ($manifest.git_global.PSObject.Properties.Name -contains $gk) {
                & git config --global --unset $gk 2>$null
            }
        }
    }
    if ($manifest.ps_user_policy -and [string]$manifest.ps_user_policy -ne '') {
        try {
            Set-ExecutionPolicy -Scope CurrentUser -ExecutionPolicy ([string]$manifest.ps_user_policy) -Force -ErrorAction SilentlyContinue
        } catch {}
    }
    Write-Host "[OK] Rolled back PowerShell profiles and user unlock settings from $($latest.Name)." -ForegroundColor Green
    exit 0
}

$ScoopDir = Resolve-ScoopDir -Explicit $ScoopDir -StatePath $StateDir
$snippet = ([System.IO.File]::ReadAllText($tplPath, [System.Text.Encoding]::UTF8)).Trim()
$patNew = [regex]::Escape('# BEGIN:winloom') + '(?!-)' + '[\s\S]*?' + [regex]::Escape('# END:winloom') + '(?!-)'
$patLegacy = [regex]::Escape('# BEGIN:better-ai-windows') + '[\s\S]*?' + [regex]::Escape('# END:better-ai-windows')
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$bdir = Join-Path $backupRoot $stamp

Write-Host "[03-os-unlock] Updating PowerShell 5.1 & 7 UTF-8 profiles, Git path flags, and ExecutionPolicy..." -ForegroundColor Cyan
if ($DryRun) {
    foreach ($tp in $profileTargets) { Write-Host "[DRY-RUN] Would upsert # BEGIN:winloom block in $tp" -ForegroundColor Yellow }
    if (-not $SkipExecutionPolicy) { Write-Host "[DRY-RUN] Would set CurrentUser ExecutionPolicy = RemoteSigned" -ForegroundColor Yellow }
    if (-not $SkipGitConfig) { Write-Host "[DRY-RUN] Would set git --global core.longpaths=true and core.quotepath=false" -ForegroundColor Yellow }
    Write-Host "[DRY-RUN] Would generate $(Join-Path $StateDir 'run-admin-unlock.ps1')" -ForegroundColor Yellow
    exit 0
}

$manifestEntries = @()
$anyProfileChanged = $false
$idx = 0
foreach ($tp in $profileTargets) {
    $idx += 1
    $existed = Test-Path $tp
    $existing = ''
    if ($existed) {
        $existing = [System.IO.File]::ReadAllText($tp, [System.Text.Encoding]::UTF8)
    }

    $evaluator = [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $snippet }
    if ($existing -match $patNew) {
        $updated = [regex]::Replace($existing, $patNew, $evaluator)
    } elseif ($existing -match $patLegacy) {
        $updated = [regex]::Replace($existing, $patLegacy, $evaluator)
    } elseif ($existing) {
        $updated = $existing.TrimEnd() + "`r`n`r`n" + $snippet + "`r`n"
    } else {
        $updated = $snippet + "`r`n"
    }

    $bakName = ''
    if ($updated -ne $existing) {
        $anyProfileChanged = $true
        New-Item -ItemType Directory -Path $bdir -Force | Out-Null
        if ($existed) {
            $bakName = "profile-$idx.bak"
            Copy-Item -Path $tp -Destination (Join-Path $bdir $bakName) -Force
        }
        $parent = Split-Path -Parent $tp
        if (-not (Test-Path $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
        [System.IO.File]::WriteAllText($tp, $updated, $utf8Bom)
    }
    $manifestEntries += @{ target = $tp; existed = $existed; backup_file = $bakName }
}

$prevUserPolicy = ''
try { $prevUserPolicy = [string](Get-ExecutionPolicy -Scope CurrentUser) } catch {}
if (-not $SkipExecutionPolicy) {
    try {
        if ($prevUserPolicy -notin @('RemoteSigned', 'Unrestricted', 'Bypass')) {
            Set-ExecutionPolicy -Scope CurrentUser -ExecutionPolicy RemoteSigned -Force -ErrorAction Stop
            Write-Host "[OK] CurrentUser ExecutionPolicy -> RemoteSigned" -ForegroundColor Green
        }
    } catch {
        Write-Warning "Could not update CurrentUser ExecutionPolicy (possibly overridden by Group Policy): $($_.Exception.Message)"
    }
}

$gitBackup = @{}
if ((-not $SkipGitConfig) -and (Get-Command git -ErrorAction SilentlyContinue)) {
    $oldLp = (& git config --global --get core.longpaths 2>$null)
    $oldQp = (& git config --global --get core.quotepath 2>$null)
    $gitBackup['core.longpaths'] = if ($LASTEXITCODE -eq 0 -or $oldLp) { [string]$oldLp } else { '' }
    $gitBackup['core.quotepath'] = if ($oldQp) { [string]$oldQp } else { '' }
    & git config --global core.longpaths true
    & git config --global core.quotepath false
    Write-Host "[OK] Git global core.longpaths=true & core.quotepath=false (UTF-8 Chinese filenames enabled)" -ForegroundColor Green
}

if ($anyProfileChanged -or (-not (Test-Path $backupRoot))) {
    New-Item -ItemType Directory -Path $bdir -Force | Out-Null
    $manifestPayload = @{
        timestamp      = $stamp
        entries        = $manifestEntries
        ps_user_policy = $prevUserPolicy
        git_global     = $gitBackup
    }
    [System.IO.File]::WriteAllText(
        (Join-Path $bdir 'manifest.json'),
        (($manifestPayload | ConvertTo-Json -Depth 5) + "`n"),
        $utf8NoBom
    )
}

# Generate aggregated elevated script (snapshots prior state to admin-snapshot.json, supports -WhatIf and -Restore)
if (-not (Test-Path $StateDir)) { New-Item -ItemType Directory -Path $StateDir -Force | Out-Null }
$adminScriptPath = Join-Path $StateDir 'run-admin-unlock.ps1'
$evExePath = (Join-Path $ScoopDir 'apps\everything\current\Everything.exe') -replace "'", "''"
$evIniPath = (Join-Path $ScoopDir 'apps\everything\current\Everything.ini') -replace "'", "''"
$snapPathEsc = (Join-Path $StateDir 'backups\admin-snapshot.json') -replace "'", "''"
$sudoFlag = if ($IncludeNativeSudo) { '$true' } else { '$false' }
$privacyFlag = if ($IncludePrivacyHklm) { '$true' } else { '$false' }

$adminContent = @"
[CmdletBinding(SupportsShouldProcess = `$true)]
param(
    [switch]`$Restore
)
`$ErrorActionPreference = 'Continue'
`$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not `$isAdmin) {
    Write-Warning "Please run this script in an Administrator PowerShell window."
    exit 1
}

`$snapFile = '$snapPathEsc'
`$utf8NoBom = New-Object System.Text.UTF8Encoding(`$false)
`$regTargets = @(
    @{ Path = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'; Name = 'AllowDevelopmentWithoutDevLicense'; Value = 1 },
    @{ Path = 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem'; Name = 'LongPathsEnabled'; Value = 1 }
)
if ($sudoFlag) {
    `$regTargets += @(
        @{ Path = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo'; Name = 'Enabled'; Value = 1 },
        @{ Path = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo'; Name = 'OperationsMode'; Value = 3 }
    )
}
if ($privacyFlag) {
    `$regTargets += @(
        @{ Path = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; Name = 'AllowTelemetry'; Value = 0 },
        @{ Path = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; Name = 'DoNotShowFeedbackNotifications'; Value = 1 }
    )
}
`$svcTargets = if ($privacyFlag) { @('DiagTrack', 'dmwappushservice', 'lfsvc') } else { @() }
`$taskTargets = if ($privacyFlag) {
    @(
        @{ Path = '\Microsoft\Windows\Application Experience\'; Name = 'Microsoft Compatibility Appraiser' },
        @{ Path = '\Microsoft\Windows\Application Experience\'; Name = 'MareBackup' },
        @{ Path = '\Microsoft\Windows\Application Experience\'; Name = 'PcaPatchDbTask' },
        @{ Path = '\Microsoft\Windows\Application Experience\'; Name = 'StartupAppTask' },
        @{ Path = '\Microsoft\Windows\Customer Experience Improvement Program\'; Name = 'Consolidator' },
        @{ Path = '\Microsoft\Windows\Customer Experience Improvement Program\'; Name = 'UsbCeip' },
        @{ Path = '\Microsoft\Windows\Feedback\Siuf\'; Name = 'DmClient' },
        @{ Path = '\Microsoft\Windows\Feedback\Siuf\'; Name = 'DmClientOnScenarioDownload' }
    )
} else { @() }

if (`$Restore) {
    if (-not (Test-Path `$snapFile)) {
        Write-Warning "No admin snapshot found at `$snapFile"
        exit 1
    }
    `$saved = [System.IO.File]::ReadAllText(`$snapFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    foreach (`$r in `$saved.registry) {
        if (`$PSCmdlet.ShouldProcess("`$(`$r.path)\`$(`$r.name)", 'Restore Registry')) {
            if (`$r.existed) {
                New-Item -Path `$r.path -Force | Out-Null
                Set-ItemProperty -Path `$r.path -Name `$r.name -Value `$r.old_value -Type DWord
            } else {
                Remove-ItemProperty -Path `$r.path -Name `$r.name -ErrorAction SilentlyContinue
            }
        }
    }
    foreach (`$s in `$saved.services) {
        if (`$PSCmdlet.ShouldProcess(`$s.name, "Restore StartupType=`$(`$s.start_type)")) {
            Set-Service -Name `$s.name -StartupType `$s.start_type -ErrorAction SilentlyContinue
        }
    }
    foreach (`$t in `$saved.tasks) {
        if (`$t.state -ne 'Disabled' -and `$PSCmdlet.ShouldProcess("`$(`$t.path)`$(`$t.name)", 'Enable-ScheduledTask')) {
            Enable-ScheduledTask -TaskPath `$t.path -TaskName `$t.name -ErrorAction SilentlyContinue | Out-Null
        }
    }
    Write-Host "[OK] Restored elevated settings from snapshot." -ForegroundColor Green
    exit 0
}

`$snapDir = Split-Path -Parent `$snapFile
if (-not (Test-Path `$snapDir)) { New-Item -ItemType Directory -Path `$snapDir -Force | Out-Null }
`$regSnap = New-Object System.Collections.Generic.List[object]
`$svcSnap = New-Object System.Collections.Generic.List[object]
`$taskSnap = New-Object System.Collections.Generic.List[object]
`$seenReg = @{}
`$seenSvc = @{}
`$seenTask = @{}
`$snapDirty = -not (Test-Path `$snapFile)

if (Test-Path `$snapFile) {
    try {
        `$existingSnap = [System.IO.File]::ReadAllText(`$snapFile, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
        foreach (`$item in @(`$existingSnap.registry)) {
            if (`$null -ne `$item -and `$item.path -and `$item.name) {
                `$k = ("`$(`$item.path)|`$(`$item.name)").ToLowerInvariant()
                if (-not `$seenReg.ContainsKey(`$k)) { `$seenReg[`$k] = `$true; `$regSnap.Add(`$item) }
            }
        }
        foreach (`$item in @(`$existingSnap.services)) {
            if (`$null -ne `$item -and `$item.name) {
                `$k = ([string]`$item.name).ToLowerInvariant()
                if (-not `$seenSvc.ContainsKey(`$k)) { `$seenSvc[`$k] = `$true; `$svcSnap.Add(`$item) }
            }
        }
        foreach (`$item in @(`$existingSnap.tasks)) {
            if (`$null -ne `$item -and `$item.path -and `$item.name) {
                `$k = ("`$(`$item.path)|`$(`$item.name)").ToLowerInvariant()
                if (-not `$seenTask.ContainsKey(`$k)) { `$seenTask[`$k] = `$true; `$taskSnap.Add(`$item) }
            }
        }
    } catch {
        Write-Warning "Failed to parse existing snapshot `$snapFile; preserving by creating fresh entries."
        `$snapDirty = `$true
    }
}

foreach (`$r in `$regTargets) {
    `$k = ("`$(`$r.Path)|`$(`$r.Name)").ToLowerInvariant()
    if (-not `$seenReg.ContainsKey(`$k)) {
        `$p = Get-ItemProperty -Path `$r.Path -Name `$r.Name -ErrorAction SilentlyContinue
        `$ex = (`$null -ne `$p)
        `$ov = if (`$ex) { `$p.(`$r.Name) } else { `$null }
        `$regSnap.Add(@{ path = `$r.Path; name = `$r.Name; existed = `$ex; old_value = `$ov })
        `$seenReg[`$k] = `$true
        `$snapDirty = `$true
    }
}
foreach (`$sn in `$svcTargets) {
    `$k = ([string]`$sn).ToLowerInvariant()
    if (-not `$seenSvc.ContainsKey(`$k)) {
        `$sv = Get-Service -Name `$sn -ErrorAction SilentlyContinue
        if (`$sv) {
            `$svcSnap.Add(@{ name = `$sn; start_type = [string]`$sv.StartType })
            `$seenSvc[`$k] = `$true
            `$snapDirty = `$true
        }
    }
}
foreach (`$tk in `$taskTargets) {
    `$k = ("`$(`$tk.Path)|`$(`$tk.Name)").ToLowerInvariant()
    if (-not `$seenTask.ContainsKey(`$k)) {
        `$gt = Get-ScheduledTask -TaskPath `$tk.Path -TaskName `$tk.Name -ErrorAction SilentlyContinue
        if (`$gt) {
            `$taskSnap.Add(@{ path = `$tk.Path; name = `$tk.Name; state = [string]`$gt.State })
            `$seenTask[`$k] = `$true
            `$snapDirty = `$true
        }
    }
}
if (`$snapDirty -and `$PSCmdlet.ShouldProcess(`$snapFile, 'Merge baseline admin snapshot')) {
    `$payload = @{ registry = @(`$regSnap); services = @(`$svcSnap); tasks = @(`$taskSnap) } | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText(`$snapFile, (`$payload + "`n"), `$utf8NoBom)
}

foreach (`$r in `$regTargets) {
    if (`$PSCmdlet.ShouldProcess("`$(`$r.Path)\`$(`$r.Name)", "Set DWORD = `$(`$r.Value)")) {
        New-Item -Path `$r.Path -Force | Out-Null
        Set-ItemProperty -Path `$r.Path -Name `$r.Name -Value `$r.Value -Type DWord
        Write-Host "[OK] `$(`$r.Path)\`$(`$r.Name) = `$(`$r.Value)" -ForegroundColor Green
    }
}

foreach (`$sn in `$svcTargets) {
    `$sv = Get-Service -Name `$sn -ErrorAction SilentlyContinue
    if (`$sv -and `$PSCmdlet.ShouldProcess(`$sn, 'Stop & Disable telemetry service')) {
        Stop-Service -Name `$sn -Force -ErrorAction SilentlyContinue
        Set-Service -Name `$sn -StartupType Disabled -ErrorAction SilentlyContinue
    }
}

foreach (`$tk in `$taskTargets) {
    `$gt = Get-ScheduledTask -TaskPath `$tk.Path -TaskName `$tk.Name -ErrorAction SilentlyContinue
    if (`$gt -and `$gt.State -ne 'Disabled' -and `$PSCmdlet.ShouldProcess("`$(`$tk.Path)`$(`$tk.Name)", 'Disable-ScheduledTask')) {
        Disable-ScheduledTask -TaskPath `$tk.Path -TaskName `$tk.Name -ErrorAction SilentlyContinue | Out-Null
    }
}

function Update-EverythingIni([string]`$IniPath, [System.Collections.IDictionary]`$Updates) {
    `$lines = New-Object System.Collections.Generic.List[string]
    if (Test-Path `$IniPath) {
        `$raw = [System.IO.File]::ReadAllText(`$IniPath, [System.Text.Encoding]::UTF8)
        foreach (`$ln in (`$raw -split "\r?\n")) { `$lines.Add(`$ln) }
        while (`$lines.Count -gt 0 -and `$lines[`$lines.Count - 1] -eq '') {
            `$lines.RemoveAt(`$lines.Count - 1)
        }
    }
    `$secStart = -1
    for (`$i = 0; `$i -lt `$lines.Count; `$i++) {
        if (`$lines[`$i].Trim() -ieq '[Everything]') { `$secStart = `$i; break }
    }
    if (`$secStart -lt 0) {
        `$lines.Insert(0, '[Everything]')
        `$secStart = 0
    }
    `$secEnd = `$lines.Count
    for (`$i = `$secStart + 1; `$i -lt `$lines.Count; `$i++) {
        if (`$lines[`$i].Trim() -match '^\[.+\]`$') { `$secEnd = `$i; break }
    }
    foreach (`$key in `$Updates.Keys) {
        `$val = [string]`$Updates[`$key]
        `$prefix = "`$key="
        `$replaced = `$false
        for (`$i = `$secStart + 1; `$i -lt `$secEnd; `$i++) {
            if (`$lines[`$i].StartsWith(`$prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
                `$lines[`$i] = "`$key=`$val"
                `$replaced = `$true
                break
            }
        }
        if (-not `$replaced) {
            `$lines.Insert(`$secEnd, "`$key=`$val")
            `$secEnd += 1
        }
    }
    [System.IO.File]::WriteAllText(`$IniPath, ((`$lines -join "`r`n") + "`r`n"), `$utf8NoBom)
}

`$evExe = '$evExePath'
`$evIni = '$evIniPath'
if (Test-Path `$evExe) {
    `$svc = Get-Service -Name 'Everything' -ErrorAction SilentlyContinue
    if (-not `$svc -and `$PSCmdlet.ShouldProcess(`$evExe, 'Install Everything NTFS Service')) {
        & `$evExe -install-service
        Start-Sleep -Seconds 2
    }
    if (`$PSCmdlet.ShouldProcess('Everything', 'Upsert INI to NTFS mode & Start-Service')) {
        if (Get-Process -Name 'Everything' -ErrorAction SilentlyContinue) {
            & `$evExe -exit
            Start-Sleep -Seconds 2
        }
        if (`$svc -and `$svc.Status -eq 'Running') {
            Stop-Service -Name 'Everything' -Force -ErrorAction SilentlyContinue
        }
        if (Test-Path `$evIni) {
            `$evBakDir = Join-Path (Split-Path -Parent `$snapFile) 'everything'
            New-Item -ItemType Directory -Path `$evBakDir -Force | Out-Null
            Copy-Item -Path `$evIni -Destination (Join-Path `$evBakDir ("Everything-admin-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.ini.bak')) -Force
        }
        `$ntfsKeys = [ordered]@{
            'run_as_admin'                    = '0'
            'allow_admin_options'             = '0'
            'auto_include_fixed_volumes'      = '1'
            'auto_include_removable_volumes'  = '0'
            'auto_include_fixed_refs_volumes' = '1'
        }
        Update-EverythingIni -IniPath `$evIni -Updates `$ntfsKeys
        Start-Service -Name 'Everything' -ErrorAction SilentlyContinue
        Start-Process -FilePath `$evExe -ArgumentList '-startup' -WindowStyle Hidden
        Write-Host "[OK] Everything NTFS real-time service and volume indexing ready." -ForegroundColor Green
    }
}

Write-Host "[DONE] WinLoom (经纬) elevated unlock complete. Firewall/network/proxy/RDP untouched." -ForegroundColor Cyan
"@

[System.IO.File]::WriteAllText($adminScriptPath, $adminContent, $utf8Bom)
Write-Host "[OK] 03-os-unlock completed. Elevated script generated at: $adminScriptPath" -ForegroundColor Green
