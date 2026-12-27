# Run from a dedicated interactive Windows VM with no other EqnTide instance.
param([int]$Seconds=30, [int]$Repetitions=3, [int]$Hz=10,
      [string]$Directory=$PSScriptRoot, [switch]$Boundaries, [switch]$Shortcuts)
$ErrorActionPreference='Stop'
if ($Shortcuts -and $Boundaries) {throw 'Shortcut replay measures active scrolling only'}
$cases = if ($Shortcuts) { 'shortcuts' } else { 'palette','dropdown' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class ScrollInput {
    [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hwnd,ref Point p);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] public static extern void mouse_event(int flags,int dx,int dy,int data,UIntPtr extra);
}
'@
[void][ScrollInput]::SetProcessDPIAware()
function Assert-Target {
    if ($app.HasExited -or [ScrollInput]::GetForegroundWindow() -ne $window) { throw 'Target lost focus' }
}
function Move-Client($x,$y) {
    Assert-Target
    $pt = New-Object ScrollInput+Point
    $pt.X = [int]($scale*$x)
    $pt.Y = [int]($scale*$y)
    if (![ScrollInput]::ClientToScreen($window,[ref]$pt) -or [ScrollInput]::WindowFromPoint($pt) -ne $window) {throw 'Target obscured'}
    [void][ScrollInput]::SetCursorPos($pt.X,$pt.Y)
    Start-Sleep -Milliseconds 110
}
function Send-Step([int]$value) {
    Assert-Target
    [ScrollInput]::mouse_event(2048,0,0,$value,[UIntPtr]::Zero)
}
function Select-Point($point) {
    Move-Client $point[0] $point[1]
    Assert-Target
    [ScrollInput]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    [ScrollInput]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 500
}
function Read-Checkpoint {
    Start-Sleep -Milliseconds 500
    if (Test-Path $trace) {Remove-Item -LiteralPath $trace}
    $checkpoint=Start-Process -FilePath $binary -ArgumentList '--idle-report' -PassThru
    if (!$checkpoint.WaitForExit(5000)) {throw 'Checkpoint timeout'}
    for ($i=0;$i -lt 100 -and !(Test-Path $trace);$i++) {Start-Sleep -Milliseconds 50}
    $report=Get-Content -Raw -LiteralPath $trace | ConvertFrom-Json
    $script:buckets=@($report.buckets.psobject.Properties | Sort-Object {[int]$_.Name} | ForEach-Object {$_.Value})
}
function Last-Detail($label) {
    $sample = $buckets.traces | Where-Object kind -eq $label | Select-Object -Last 1
    if (!$sample) {throw "Missing $label"}
    return $sample.detail
}
$folder=Join-Path $env:TEMP ("eqntide-scroll-"+[guid]::NewGuid())
New-Item -ItemType Directory -Path $folder | Out-Null
$results=Join-Path $Directory ("results-"+(Get-Date -Format yyyyMMdd-HHmmss))
New-Item -ItemType Directory -Path $results | Out-Null
$env:EQNTIDE_SCROLL_FIXTURE='1'
$trace=Join-Path $folder 'trace.json'
$env:EQNTIDE_IDLE_REPORT=$trace
$modes = if ($Boundaries) { 'start','end' } else { 'moving' }
foreach ($trial in 1..$Repetitions) {
 foreach ($case in $cases) {
  foreach ($version in 'before','after') {
    $binary=Join-Path $folder "$version.exe"
    if (!(Test-Path $binary)) {Copy-Item (Join-Path $Directory "$version.exe") $binary}
    $name="$version-$case-$trial"
    Write-Host $name
    $app=Start-Process -FilePath $binary -PassThru
    try {
        Start-Sleep -Seconds 4
        $app.Refresh()
        $window=$app.MainWindowHandle
        if ($window -eq [IntPtr]::Zero -or $app.MainWindowTitle -notmatch 'EqnTide') {throw 'Close existing EqnTide windows and retry'}
        [void][ScrollInput]::SetForegroundWindow($window)
        Read-Checkpoint
        $state=@($buckets.state | Where-Object {$_})[-1]
        $scale=$state.pixels_per_point
        if (!$scale) {throw 'Missing scale'}
        if ($case -eq 'palette') { Select-Point @(34,465) }
        else {
            Select-Point (Last-Detail 'settings-button')
            Move-Client 100 280
            1..16 | ForEach-Object { Send-Step -120; Start-Sleep -Milliseconds 60 }
            Read-Checkpoint
            if (!$Shortcuts) { Select-Point (Last-Detail 'category-button') }
        }
        Read-Checkpoint
        $view=Last-Detail "$case-view"
        if ($view.max -le 0) { throw 'List fits' }
        $rect=$view.rect
        Move-Client (($rect[0]+$rect[2])/2) (($rect[1]+$rect[3])/2)
        foreach ($mode in $modes) {
            if ($mode -eq 'moving') {
                Send-Step -120
                Read-Checkpoint
                $step=(Last-Detail "$case-view").offset
                if ($step -le 0) { throw 'Wheel did not move' }
                $middle=[math]::Max(1,[math]::Round($view.max/(2*$step)))
                if ($Shortcuts) { $middle=6 }
                for ($i=1;$i -lt $middle;$i++) { Send-Step -120; Start-Sleep -Milliseconds 80 }
            } elseif ($mode -eq 'end') {
                1..30 | ForEach-Object { Send-Step -120; Start-Sleep -Milliseconds 60 }
            }
            if ($Boundaries) {
                $name="$version-$case-$mode-$trial"
                Write-Host $name
            }
            Start-Sleep -Seconds 5
            Read-Checkpoint
            $anchor=Last-Detail "$case-view"
            if ($mode -eq 'start' -and $anchor.offset -gt 1) {throw 'Start not reached'}
            if ($mode -eq 'end' -and [math]::Abs($anchor.max-$anchor.offset) -gt 1) {throw 'End not reached'}
            $baseline=@($buckets.traces | Where-Object kind -eq 'wheel-step').Count
            $app.Refresh()
            $start=$app.TotalProcessorTime.TotalSeconds
            $clock=[Diagnostics.Stopwatch]::StartNew()
            for ($i=0;$i -lt $Seconds*$Hz;$i++) {
                if ($Shortcuts) {
                    if (($i % (2*$Hz)) -lt $Hz) { Send-Step -120 } else { Send-Step 120 }
                } elseif ($mode -eq 'end' -or ($mode -eq 'moving' -and ($i%2))) { Send-Step -120 } else { Send-Step 120 }
                $remaining=1000*($i+1)/$Hz-$clock.Elapsed.TotalMilliseconds
                if ($remaining -ge 1) {Start-Sleep -Milliseconds ([int]$remaining)}
            }
            $elapsed=$clock.Elapsed.TotalSeconds
            $app.Refresh()
            $cpu=100*($app.TotalProcessorTime.TotalSeconds-$start)/$elapsed
            Start-Sleep -Seconds 5
            Read-Checkpoint
            $received=@($buckets.traces | Where-Object kind -eq 'wheel-step').Count-$baseline
            $gpuLog=Join-Path $env:LOCALAPPDATA 'eqntide\EqnTide\data\logs\desktop_gpu.log'
            $adapter=[string](Get-Content -Raw -LiteralPath $gpuLog)
            Copy-Item $trace (Join-Path $results "$name.trace.json")
            if ($received -ne $Seconds*$Hz -or ($buckets.counts.'trace-truncated' -gt 0)) {throw "Invalid input count or trace truncation ($received)"}
            if ($Boundaries) {
                $samples = @($buckets.traces | Where-Object kind -eq 'wheel-step')
                $first = $samples[$baseline].elapsed_us
                $views = @($buckets.traces | Where-Object { $_.kind -eq "$case-view" -and $_.elapsed_us -ge $first })
                if (!$views.Count) {throw 'Missing boundary samples'}
                foreach ($sample in $views) {
                    if ([math]::Abs($sample.detail.offset-$anchor.offset) -gt 1) {throw 'Unexpected motion'}
                }
            }
            @{mode=$mode; cpu=$cpu; seconds=$elapsed; received=$received; renderer=$adapter; gpu=$null; scale=$scale;
              viewport=$state.viewport; vcpu=[Environment]::ProcessorCount; os=[Environment]::OSVersion.VersionString;
              sha256=(Get-FileHash $binary).Hash} | ConvertTo-Json | Set-Content (Join-Path $results "$name.json")
        }
    } finally {
        if (!$app.HasExited) { [void]$app.CloseMainWindow(); if (!$app.WaitForExit(5000)) {throw 'Close the benchmark window'} }
    }
  }
 }
}
Remove-Item -LiteralPath $folder -Recurse
