<#
.SYNOPSIS
  Registers or removes the eqntide:// URI protocol handler for EqnTide Desktop.
#>

param(
    [switch]$AllUsers,
    [switch]$Uninstall,
    [string]$BaseDir
)

$ErrorActionPreference = 'Stop'

$ScriptDir = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
. (Join-Path $ScriptDir 'common.ps1')
if (-not $PSBoundParameters.ContainsKey('BaseDir') -or -not $BaseDir) {
    $SourceRoot = Get-EqnTideSourceRoot -ScriptDir $ScriptDir
    $BaseDir = Get-EqnTideInstallRoot -ScriptDir $ScriptDir -RootMarker 'eqntide-desktop.exe' -SourceRoot $SourceRoot
}
$BaseDir = [IO.Path]::GetFullPath($BaseDir.TrimEnd('\', '/'))
$Exe = [IO.Path]::GetFullPath((Join-Path $BaseDir 'eqntide-desktop.exe'))
if ((Test-Path -LiteralPath (Join-Path $BaseDir 'Cargo.toml')) -and -not (Test-Path -LiteralPath $Exe)) {
    $Exe = [IO.Path]::GetFullPath((Join-Path $BaseDir 'target\release\eqntide-desktop.exe'))
}

function Test-IsAdministrator {
    $Identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $Principal = New-Object Security.Principal.WindowsPrincipal($Identity)
    return $Principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-HklmUriCommand {
    return Get-HklmValue -SubKey 'Software\Classes\eqntide\shell\open\command'
}

function Set-HklmUriProtocol {
    param([Parameter(Mandatory)][string]$CommandValue)
    $BaseKey = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine, (Get-HklmRegistryView))
    try {
        $RootKey = $BaseKey.CreateSubKey('Software\Classes\eqntide')
        try {
            $RootKey.SetValue('', 'URL:EqnTide Protocol', [Microsoft.Win32.RegistryValueKind]::String)
            $RootKey.SetValue('URL Protocol', '', [Microsoft.Win32.RegistryValueKind]::String)
        } finally {
            $RootKey.Dispose()
        }
        $CmdKey = $BaseKey.CreateSubKey('Software\Classes\eqntide\shell\open\command')
        try {
            $CmdKey.SetValue('', $CommandValue, [Microsoft.Win32.RegistryValueKind]::String)
        } finally {
            $CmdKey.Dispose()
        }
    } finally {
        $BaseKey.Dispose()
    }
}

function Remove-HklmUriProtocol {
    $BaseKey = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine, (Get-HklmRegistryView))
    try {
        $BaseKey.DeleteSubKeyTree('Software\Classes\eqntide', $false)
    } finally {
        $BaseKey.Dispose()
    }
}

function Set-UriProtocolKey {
    param(
        [Parameter(Mandatory)][string]$KeyPath,
        [Parameter(Mandatory)][string]$CommandValue
    )
    New-Item -Path $KeyPath -Force | Out-Null
    Set-Item -Path $KeyPath -Value 'URL:EqnTide Protocol'
    New-ItemProperty -Path $KeyPath -Name 'URL Protocol' -Value '' -PropertyType String -Force | Out-Null
    $CommandKey = Join-Path $KeyPath 'shell\open\command'
    New-Item -Path $CommandKey -Force | Out-Null
    Set-Item -Path $CommandKey -Value $CommandValue
}

$HkcuKey = 'HKCU:\Software\Classes\eqntide'
$CommandValue = '"' + $Exe + '" "%1"'
$IsAdmin = Test-IsAdministrator

if ($Uninstall) {
    if (Test-Path -LiteralPath $HkcuKey) {
        Remove-Item -LiteralPath $HkcuKey -Recurse -Force
    }
    if ($IsAdmin) {
        $ExistingCmd = Get-HklmUriCommand
        if ($AllUsers -or ($ExistingCmd -and ([string]$ExistingCmd).IndexOf($Exe, [StringComparison]::OrdinalIgnoreCase) -ge 0)) {
            Remove-HklmUriProtocol
        }
    }
    exit 0
}

$TargetAllUsers = $AllUsers -or (Test-UnderProgramFiles -Path $BaseDir)
if ($TargetAllUsers -and $IsAdmin) {
    Set-HklmUriProtocol -CommandValue $CommandValue
    if (Test-Path -LiteralPath $HkcuKey) {
        Remove-Item -LiteralPath $HkcuKey -Recurse -Force -ErrorAction SilentlyContinue
    }
    exit 0
}

# Standard users running against an all-user Program Files install cannot write HKLM;
# if HKLM already routes eqntide:// to this executable, ensure stale HKCU does not shadow it.
$ExistingHklmCmd = Get-HklmUriCommand
if ($ExistingHklmCmd -and ([string]$ExistingHklmCmd).Equals($CommandValue, [StringComparison]::OrdinalIgnoreCase)) {
    if (Test-Path -LiteralPath $HkcuKey) {
        Remove-Item -LiteralPath $HkcuKey -Recurse -Force -ErrorAction SilentlyContinue
    }
    exit 0
}

if ($AllUsers -and -not $IsAdmin) {
    throw 'Administrator privileges are required to register eqntide:// under HKLM.'
}

Set-UriProtocolKey -KeyPath $HkcuKey -CommandValue $CommandValue
