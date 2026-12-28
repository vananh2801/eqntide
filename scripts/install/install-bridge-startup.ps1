<# Per-user Windows bridge startup; never registers a machine-wide service. #>
param(
    [switch]$Uninstall,
    [switch]$Stop,
    [switch]$IncludeDesktop,
    [switch]$Launch,
    [switch]$NoStartup,
    [string]$BaseDir = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')
$SourceRoot = Get-EqnTideSourceRoot -ScriptDir $PSScriptRoot
if ($SourceRoot -and -not $PSBoundParameters.ContainsKey('BaseDir')) {
    $BaseDir = $SourceRoot
}
$BaseDir = [IO.Path]::GetFullPath($BaseDir.TrimEnd('\', '/'))
$Exe = [IO.Path]::GetFullPath((Join-Path $BaseDir 'eqntide-cli.exe'))
$Desktop = [IO.Path]::GetFullPath((Join-Path $BaseDir 'eqntide-desktop.exe'))
$LaunchScript = $PSCommandPath
if ($SourceRoot) {
    if (-not (Test-Path -LiteralPath $Exe)) { $Exe = Join-Path $BaseDir 'target\release\eqntide-cli.exe' }
    if (-not (Test-Path -LiteralPath $Desktop)) { $Desktop = Join-Path $BaseDir 'target\release\eqntide-desktop.exe' }
}
$Startup = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\EqnTide Bridge.vbs'

function Get-OwnedBridge {
    # Match the full executable path and server mode, never unrelated CLI jobs.
    @(Get-CimInstance Win32_Process -Filter "Name = 'eqntide-cli.exe'" | Where-Object {
        $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -eq $Exe -and
        $_.CommandLine -match '(?:^|\s)--server(?:\s|$)'
    })
}

function Get-OwnedCli {
    @(Get-CimInstance Win32_Process -Filter "Name = 'eqntide-cli.exe'" | Where-Object {
        $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -eq $Exe
    })
}

function Get-OwnedDesktop {
    @(Get-CimInstance Win32_Process -Filter "Name = 'eqntide-desktop.exe'" | Where-Object {
        $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -eq $Desktop
    })
}

if ($Uninstall -or $Stop) {
    if ($Uninstall) { Remove-Item -LiteralPath $Startup -Force -ErrorAction SilentlyContinue }
    # Stop our hidden supervisor first so it cannot restart the child; match both the
    # invoked script path (e.g. NSIS $PLUGINSDIR) and the installed script under $BaseDir.
    $MatchScripts = @(
        $LaunchScript,
        [IO.Path]::GetFullPath((Join-Path $BaseDir 'scripts\install-bridge-startup.ps1')),
        [IO.Path]::GetFullPath((Join-Path $BaseDir 'install-bridge-startup.ps1'))
    ) | Select-Object -Unique
    foreach ($Runner in @(Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" | Where-Object {
        if ($_.ProcessId -eq $PID -or -not $_.CommandLine -or ($_.CommandLine -notmatch '(?:^|\s)-Launch(?:\s|$)')) {
            return $false
        }
        $Cmd = $_.CommandLine
        foreach ($Candidate in $MatchScripts) {
            if ($Candidate -and $Cmd.IndexOf($Candidate, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                return $true
            }
        }
        return $false
    })) {
        Stop-Process -Id $Runner.ProcessId -Force -ErrorAction Stop
        Wait-Process -Id $Runner.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
    }
    if ($Uninstall -or $IncludeDesktop) {
        foreach ($Process in (Get-OwnedDesktop)) {
            try {
                $Proc = Get-Process -Id $Process.ProcessId -ErrorAction SilentlyContinue
                if ($Proc -and $Proc.MainWindowHandle -ne 0) {
                    [void]$Proc.CloseMainWindow()
                    [void]$Proc.WaitForExit(2000)
                }
            } catch {}
            if (Get-Process -Id $Process.ProcessId -ErrorAction SilentlyContinue) {
                Stop-Process -Id $Process.ProcessId -Force -ErrorAction Stop
                Wait-Process -Id $Process.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
            }
        }
    }
    $CliTargets = if ($Uninstall) { Get-OwnedCli } else { Get-OwnedBridge }
    foreach ($Process in $CliTargets) {
        Stop-Process -Id $Process.ProcessId -Force -ErrorAction Stop
        Wait-Process -Id $Process.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
    }
    if ($Uninstall) {
        $BridgeStateDir = Join-Path $env:LOCALAPPDATA 'EqnTide'
        if (Test-Path -LiteralPath $BridgeStateDir) {
            Remove-Item -LiteralPath $BridgeStateDir -Recurse -Force -ErrorAction SilentlyContinue
        }
        $DesktopVendorDir = Join-Path $env:LOCALAPPDATA 'eqntide'
        $DesktopDataDir = Join-Path $DesktopVendorDir 'EqnTide'
        if (Test-Path -LiteralPath $DesktopDataDir) {
            Remove-Item -LiteralPath $DesktopDataDir -Recurse -Force -ErrorAction SilentlyContinue
        }
        if ((Test-Path -LiteralPath $DesktopVendorDir) -and @(Get-ChildItem -LiteralPath $DesktopVendorDir -Force -ErrorAction SilentlyContinue).Count -eq 0) {
            Remove-Item -LiteralPath $DesktopVendorDir -Force -ErrorAction SilentlyContinue
        }
        $TempStateDir = Join-Path ([IO.Path]::GetTempPath()) 'EqnTide'
        if (Test-Path -LiteralPath $TempStateDir) {
            Remove-Item -LiteralPath $TempStateDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    exit 0
}

if (!(Test-Path -LiteralPath $Exe)) { throw "Bridge executable missing: $Exe" }
if (!$Launch) {
    $UseStartupVbs = (-not $NoStartup) -and (-not (Test-AllUserInstall -InstallDir $BaseDir))
    if ($UseStartupVbs) {
        $Command = 'powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + $PSCommandPath + '" -Launch -BaseDir "' + $BaseDir + '"'
        $Vbs = 'CreateObject("WScript.Shell").Run "' + $Command.Replace('"', '""') + '", 0, False'
        New-Item -ItemType Directory -Path (Split-Path -Parent $Startup) -Force | Out-Null
        Set-Content -LiteralPath $Startup -Value $Vbs -Encoding Unicode
        Start-Process -FilePath 'wscript.exe' -ArgumentList ('"' + $Startup + '"') | Out-Null
    } else {
        if (Test-Path -LiteralPath $Startup) {
            Remove-Item -LiteralPath $Startup -Force -ErrorAction SilentlyContinue
        }
        $PsArgs = @(
            '-NoProfile',
            '-NonInteractive',
            '-WindowStyle', 'Hidden',
            '-ExecutionPolicy', 'Bypass',
            '-File', ('"' + $PSCommandPath + '"'),
            '-Launch',
            '-BaseDir', ('"' + $BaseDir + '"')
        )
        Start-Process -FilePath 'powershell.exe' -ArgumentList $PsArgs -WindowStyle Hidden | Out-Null
    }
    for ($Attempt = 0; $Attempt -lt 30; $Attempt++) {
        Start-Sleep -Milliseconds 250
        try {
            $Health = Invoke-RestMethod 'http://127.0.0.1:17890/health' -TimeoutSec 1
            if ($Health.server -eq 'eqntide-bridge') { exit 0 }
        } catch {}
    }
    throw 'Background bridge did not become ready. Inspect %LOCALAPPDATA%\EqnTide\logs.'
}

# One supervisor per installation and login session. It also waits while an
# already-open desktop owns the port, then takes over after that desktop exits.
$Hash = [Security.Cryptography.SHA256]::Create()
$Key = [BitConverter]::ToString($Hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($Exe.ToLowerInvariant()))).Replace('-', '')
$Mutex = New-Object Threading.Mutex($false, ('Local\EqnTideBridge-' + $Key))
$Owned = $false
try {
    try { $Owned = $Mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $Owned = $true }
    if (!$Owned) { exit 0 }
    $env:EQNTIDE_DESKTOP_BIN = $Desktop
    $Logs = Join-Path $env:LOCALAPPDATA 'EqnTide\logs'
    New-Item -ItemType Directory -Path $Logs -Force | Out-Null
    while ($true) {
        try {
            $Running = @(Get-OwnedBridge)
            if ($Running.Count -gt 0) {
                Wait-Process -Id $Running[0].ProcessId -ErrorAction SilentlyContinue
            } else {
                $Occupied = $false
                try {
                    $Health = Invoke-RestMethod 'http://127.0.0.1:17890/health' -TimeoutSec 2
                    $Occupied = $Health.server -eq 'eqntide-bridge'
                } catch {}
                if (!$Occupied) {
                    $Child = Start-Process -FilePath $Exe -ArgumentList '--server' -WorkingDirectory $BaseDir -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $Logs 'bridge.out.log') -RedirectStandardError (Join-Path $Logs 'bridge.err.log')
                    Wait-Process -Id $Child.Id -ErrorAction SilentlyContinue
                }
            }
        } catch {
            Add-Content -LiteralPath (Join-Path $Logs 'startup.log') -Value $_
        }
        Start-Sleep -Seconds 3
    }
} finally {
    if ($Owned) { $Mutex.ReleaseMutex() }
    $Mutex.Dispose()
    $Hash.Dispose()
}
