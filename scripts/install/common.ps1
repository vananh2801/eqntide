# Shared layout and registry helpers for Windows installation scripts.

function Get-EqnTideSourceRoot {
    param([Parameter(Mandatory)][string]$ScriptDir)
    $Parent = Split-Path -Parent $ScriptDir
    if (-not $Parent) { return $null }
    $Root = Split-Path -Parent $Parent
    if ($Root -and (Test-Path -LiteralPath (Join-Path $Root 'Cargo.toml')) -and (Test-Path -LiteralPath (Join-Path $Root 'addins'))) {
        return $Root
    }
    return $null
}

function Get-EqnTideInstallRoot {
    param(
        [Parameter(Mandatory)][string]$ScriptDir,
        [Parameter(Mandatory)][string]$RootMarker,
        [string]$SourceRoot
    )
    if ($SourceRoot) { return $SourceRoot }
    if (Test-Path -LiteralPath (Join-Path $ScriptDir $RootMarker)) { return $ScriptDir }
    return Split-Path -Parent $ScriptDir
}

function Get-HklmRegistryView {
    if ([Environment]::Is64BitOperatingSystem) {
        return [Microsoft.Win32.RegistryView]::Registry64
    }
    return [Microsoft.Win32.RegistryView]::Default
}

function Get-HklmValue {
    param(
        [Parameter(Mandatory)][string]$SubKey,
        [string]$Name = ''
    )
    $BaseKey = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine, (Get-HklmRegistryView))
    try {
        $Key = $BaseKey.OpenSubKey($SubKey, $false)
        if (-not $Key) { return $null }
        try {
            return $Key.GetValue($Name, $null)
        } finally {
            $Key.Dispose()
        }
    } finally {
        $BaseKey.Dispose()
    }
}

function Test-UnderProgramFiles {
    param([Parameter(Mandatory)][string]$Path)
    $NormalizedPath = ([IO.Path]::GetFullPath($Path)).TrimEnd('\', '/')
    $ProgramFilesDirs = @(
        $env:ProgramW6432,
        $env:ProgramFiles,
        ${env:ProgramFiles(x86)},
        [Environment]::GetFolderPath('ProgramFiles'),
        [Environment]::GetFolderPath('ProgramFilesX86')
    ) | Where-Object { $_ } | ForEach-Object { ([IO.Path]::GetFullPath([string]$_)).TrimEnd('\', '/') } | Select-Object -Unique
    foreach ($Root in $ProgramFilesDirs) {
        if ($NormalizedPath.Equals($Root, [StringComparison]::OrdinalIgnoreCase) -or
            $NormalizedPath.StartsWith(($Root + '\'), [StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }
    return $false
}

function Test-AllUserInstall {
    param([Parameter(Mandatory)][string]$InstallDir)
    $NormalizedInstallDir = ([IO.Path]::GetFullPath($InstallDir)).TrimEnd('\', '/')
    if (Test-UnderProgramFiles -Path $NormalizedInstallDir) { return $true }

    $Loc = Get-HklmValue -SubKey 'Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide' -Name 'InstallLocation'
    if ($Loc) {
        $NormalizedLoc = ([IO.Path]::GetFullPath([string]$Loc)).TrimEnd('\', '/')
        if ($NormalizedLoc.Equals($NormalizedInstallDir, [StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }

    $RunCmd = Get-HklmValue -SubKey 'Software\Microsoft\Windows\CurrentVersion\Run' -Name 'EqnTideSession'
    if ($RunCmd -and ([string]$RunCmd).IndexOf($NormalizedInstallDir, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
        return $true
    }

    return $false
}
