<#
.SYNOPSIS
  Idempotently synchronizes per-user EqnTide Office/WPS add-ins and ensures the per-user bridge supervisor is running.
#>

param(
    [switch]$Force,
    [switch]$NoBridge,
    [switch]$Strict,
    [string]$BaseDir
)

$ErrorActionPreference = 'Stop'

$ScriptDir = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
. (Join-Path $ScriptDir 'common.ps1')
$SourceRoot = Get-EqnTideSourceRoot -ScriptDir $ScriptDir

if (-not $PSBoundParameters.ContainsKey('BaseDir') -or -not $BaseDir) {
    $BaseDir = Get-EqnTideInstallRoot -ScriptDir $ScriptDir -RootMarker 'word-template' -SourceRoot $SourceRoot
}
$BaseDir = [IO.Path]::GetFullPath($BaseDir.TrimEnd('\', '/'))

if (Test-Path -LiteralPath (Join-Path $ScriptDir 'install-addin.ps1')) {
    $AddinScript = Join-Path $ScriptDir 'install-addin.ps1'
} else {
    $AddinScript = Join-Path $BaseDir 'scripts\install-addin.ps1'
}
if (Test-Path -LiteralPath (Join-Path $ScriptDir 'install-bridge-startup.ps1')) {
    $BridgeScript = Join-Path $ScriptDir 'install-bridge-startup.ps1'
} else {
    $BridgeScript = Join-Path $BaseDir 'scripts\install-bridge-startup.ps1'
}

$StateDir = Join-Path $env:LOCALAPPDATA 'EqnTide'
$LogsDir = Join-Path $StateDir 'logs'
$StampFile = Join-Path $StateDir 'session-setup-stamp.txt'
$SessionLog = Join-Path $LogsDir 'session-setup.log'

function Write-SessionLog {
    param([Parameter(Mandatory)][string]$Message)
    try {
        New-Item -ItemType Directory -Path $LogsDir -Force | Out-Null
        $Line = "[{0}] {1}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Message
        Add-Content -LiteralPath $SessionLog -Value $Line -Encoding UTF8
    } catch {}
}

function Get-InstalledVersion {
    param([Parameter(Mandatory)][string]$InstallDir)
    $DisplayVersion = Get-HklmValue -SubKey 'Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide' -Name 'DisplayVersion'
    if ($DisplayVersion) {
        return ([string]$DisplayVersion).Trim()
    }

    $CliExe = Join-Path $InstallDir 'eqntide-cli.exe'
    if (-not (Test-Path -LiteralPath $CliExe) -and $SourceRoot) {
        $CliExe = Join-Path $InstallDir 'target\release\eqntide-cli.exe'
    }
    if (Test-Path -LiteralPath $CliExe) {
        try {
            $VersionLine = (& $CliExe --version 2>$null | Select-Object -First 1)
            if ($VersionLine -match '(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)') {
                return $Matches[1]
            }
        } catch {}
    }

    return 'unknown'
}

function Remove-StalePerUserInstallArtifacts {
    # HKCR resolves HKCU before HKLM, so stale per-user URI keys would shadow Program Files.
    $HkcuUriKey = 'HKCU:\Software\Classes\eqntide'
    if (Test-Path -LiteralPath $HkcuUriKey) {
        Remove-Item -LiteralPath $HkcuUriKey -Recurse -Force -ErrorAction SilentlyContinue
    }

    # Login startup is driven by HKLM\...\Run\EqnTideSession in all-user installs.
    $LegacyStartupVbs = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\EqnTide Bridge.vbs'
    if (Test-Path -LiteralPath $LegacyStartupVbs) {
        Remove-Item -LiteralPath $LegacyStartupVbs -Force -ErrorAction SilentlyContinue
    }

    # Clean stale HKCU uninstall entry if it points to the legacy per-user folder.
    $HkcuUninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide'
    if (Test-Path -LiteralPath $HkcuUninstall) {
        $LegacyDir = Join-Path $env:LOCALAPPDATA 'Programs\EqnTide'
        $UninstallStr = (Get-ItemProperty -LiteralPath $HkcuUninstall -Name 'UninstallString' -ErrorAction SilentlyContinue).UninstallString
        if ($UninstallStr -and $UninstallStr.IndexOf($LegacyDir, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            Remove-Item -LiteralPath $HkcuUninstall -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

$IsAllUser = Test-AllUserInstall -InstallDir $BaseDir
if ($IsAllUser) {
    Remove-StalePerUserInstallArtifacts
}

$Version = Get-InstalledVersion -InstallDir $BaseDir
$ExpectedStamp = "$Version|$BaseDir"
$RawStamp = if (Test-Path -LiteralPath $StampFile) {
    Get-Content -Raw -LiteralPath $StampFile -ErrorAction SilentlyContinue
} else {
    $null
}
$CurrentStamp = if ($null -ne $RawStamp) { ([string]$RawStamp).Trim() } else { '' }

$WpsJsAddons = Join-Path $env:APPDATA 'Kingsoft\wps\jsaddons'
$ExpectedTargets = @(
    (Join-Path $env:APPDATA 'Microsoft\Word\STARTUP\EqnTide.dotm'),
    (Join-Path $env:APPDATA 'Microsoft\AddIns\EqnTide.ppam'),
    (Join-Path $WpsJsAddons 'EqnTide_1.0.0\main.js'),
    (Join-Path $WpsJsAddons 'EqnTideSlides_1.0.0\main.js'),
    (Join-Path $WpsJsAddons 'publish.xml'),
    (Join-Path $WpsJsAddons 'authaddin.json')
)

$TargetsPresent = $true
foreach ($Target in $ExpectedTargets) {
    if (-not (Test-Path -LiteralPath $Target)) {
        $TargetsPresent = $false
        break
    }
}

if ($Force -or ($CurrentStamp -ne $ExpectedStamp) -or (-not $TargetsPresent)) {
    if (-not (Test-Path -LiteralPath $AddinScript)) {
        $Msg = "Add-in setup script missing: $AddinScript"
        Write-SessionLog $Msg
        if ($Strict) { throw $Msg }
    } else {
        try {
            $null = & $AddinScript
            New-Item -ItemType Directory -Path $StateDir -Force | Out-Null
            $TempStamp = Join-Path $StateDir ('session-setup-stamp.' + [Guid]::NewGuid().ToString('N') + '.tmp')
            [IO.File]::WriteAllText($TempStamp, ($ExpectedStamp + "`n"), [Text.UTF8Encoding]::new($false))
            Move-Item -LiteralPath $TempStamp -Destination $StampFile -Force
        } catch {
            # Non-fatal at login if Word/PowerPoint/WPS currently locks a template file;
            # leave the stamp unwritten so the next login retries automatically.
            Write-SessionLog ("Add-in synchronization deferred: " + $_.Exception.Message)
            if ($Strict) { throw }
        }
    }
}

if (-not $NoBridge -and (Test-Path -LiteralPath $BridgeScript)) {
    try {
        if ($IsAllUser) {
            & $BridgeScript -BaseDir $BaseDir -NoStartup
        } else {
            & $BridgeScript -BaseDir $BaseDir
        }
    } catch {
        Write-SessionLog ("Bridge startup failed: " + $_.Exception.Message)
        if ($Strict) { throw }
    }
}
