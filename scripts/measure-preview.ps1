# Compare frozen builds in a scratch show; never attach to the operator's API.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$FfmpegBin,
    [Parameter(Mandatory)][string]$Template,
    [Parameter(Mandatory)][string]$Output,
    [ValidateRange(1,65535)][int]$Port = 18089,
    [ValidateRange(5,3600)][int]$Seconds = 30,
    [ValidateRange(5,900)][int]$Warmup = 60,
    [string]$ShaderDirectory,
    [switch]$Headless,
    [switch]$WindowedOutput
)
$ErrorActionPreference='Stop'
if($Port -eq 8080){throw 'Use an isolated test port, not the operator port.'}
$probe=[Net.Sockets.TcpClient]::new()
try {
    try { $open=$probe.ConnectAsync('127.0.0.1',$Port).Wait(250) } catch { $open=$false }
    if($open -and $probe.Connected){throw "Port $Port is already in use; refuse to attach to another app."}
} finally { $probe.Dispose() }
if(Test-Path -LiteralPath $Output){throw 'Use a fresh output directory for each run.'}
$Binary=(Resolve-Path -LiteralPath $Binary).Path
$FfmpegBin=(Resolve-Path -LiteralPath $FfmpegBin).Path
$Template=(Resolve-Path -LiteralPath $Template).Path
New-Item -ItemType Directory -Path $Output | Out-Null
$Output=(Resolve-Path -LiteralPath $Output).Path
$show=Join-Path $Output 'show'
Copy-Item -LiteralPath $Template -Destination $show -Recurse
$url="http://127.0.0.1:$Port/api"
function State { Invoke-RestMethod "$url/state" -TimeoutSec 5 }
function Command($value) {
    Invoke-RestMethod "$url/command" -Method Post -ContentType application/json -Body ($value|ConvertTo-Json -Depth 10 -Compress) -TimeoutSec 5 | Out-Null
}
function Gpu-Snapshot {
    if(Get-Command nvidia-smi -ErrorAction SilentlyContinue){
        @(& nvidia-smi --query-gpu=name,pstate,utilization.gpu,clocks.gr,clocks.mem,power.draw,temperature.gpu --format=csv)
    }
}
$oldPath=$env:PATH
$recentFile=Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Nida/recent-shows.json'
$recentBefore=if(Test-Path -LiteralPath $recentFile){@(Get-Content -Raw -LiteralPath $recentFile|ConvertFrom-Json)}else{@()}
$process=$null
$ownsApi=$false
try {
    $env:PATH="$FfmpegBin;$oldPath"
    $arguments=@('--workspace',('"'+$show+'"'),'--port',"$Port",'--no-osc','--no-ndi','--no-camera','--no-screen-capture','--no-powerpoint','--no-html')
    if($Headless){$arguments+='--headless'}
    if($ShaderDirectory){$arguments+=@('--shader-dir',('"'+(Resolve-Path -LiteralPath $ShaderDirectory).Path+'"'))}
    # No unrelated bundled shader library in the minimal fixture. Supply
    # ShaderDirectory explicitly for a full-show qualification.
    $process=Start-Process -FilePath $Binary -ArgumentList $arguments -WorkingDirectory $Output -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $Output 'stdout.log') -RedirectStandardError (Join-Path $Output 'stderr.log')
    $deadline=[DateTime]::UtcNow.AddSeconds(90)
    do {
        if($process.HasExited){throw "Test app exited: $($process.ExitCode)"}
        try{$state=State;break}catch{if([DateTime]::UtcNow -gt $deadline){throw};Start-Sleep -Milliseconds 250}
    } while($true)
    $owner=@(Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction Stop).OwningProcess
    if($process.Id -notin $owner){throw 'API port does not belong to the test process.'}
    $ownsApi=$true
    if($WindowedOutput){Command 'CreateOutput'}
    $start=[DateTime]::UtcNow
    while(([DateTime]::UtcNow-$start).TotalSeconds -lt $Warmup){Start-Sleep -Milliseconds 500;if($process.HasExited){throw 'Test app exited during warmup'}}
    if(Get-ChildItem -LiteralPath (Join-Path $show '.varda') -Filter '*.not-loaded-*.json' -ErrorAction SilentlyContinue){throw 'Fixture failed to load; refuse a quarantined-show performance result.'}
    $gpuBefore=Gpu-Snapshot
    $before=State
    if(@($before.mixer.channels|ForEach-Object decks|Where-Object video_playback).Count -eq 0){throw 'Fixture has no loaded video; refuse an empty-show performance result.'}
    $cpuBefore=(Get-Process -Id $process.Id).TotalProcessorTime.TotalSeconds
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $samples=@()
    do {
        Start-Sleep -Milliseconds 500
        $s=State
        $samples += [pscustomobject]@{
            elapsed=$watch.Elapsed.TotalSeconds
            frame_count=$s.frame_count
            render_fps=$s.fps
            mean_ms=$s.pacing.interval_mean_ms
            jitter_ms=$s.pacing.interval_stdev_ms
            max_ms=$s.pacing.interval_max_ms
            main=$s.pacing.control_monitors.main
            preview=$s.pacing.control_monitors.preview
            parts=$s.pacing.parts
            control_parts=$s.pacing.control_parts
            outputs=$s.pacing.outputs
            video=@($s.mixer.channels|ForEach-Object decks|Where-Object video_playback|ForEach-Object { $_.video_playback.delivery })
        }
    } while($watch.Elapsed.TotalSeconds -lt $Seconds)
    $watch.Stop()
    $after=$s
    $cpuAfter=(Get-Process -Id $process.Id).TotalProcessorTime.TotalSeconds
    $elapsed=$watch.Elapsed.TotalSeconds
    $gpuAfter=Gpu-Snapshot
    $videoBefore=@($before.mixer.channels|ForEach-Object decks|Where-Object video_playback|ForEach-Object {$_.video_playback.delivery})
    $videoAfter=@($after.mixer.channels|ForEach-Object decks|Where-Object video_playback|ForEach-Object {$_.video_playback.delivery})
    function Video-Delta([string]$field) {
        ($videoAfter|Measure-Object -Property $field -Sum).Sum-($videoBefore|Measure-Object -Property $field -Sum).Sum
    }
    $summary=[ordered]@{
        binary_sha256=(Get-FileHash -LiteralPath $Binary -Algorithm SHA256).Hash
        headless=[bool]$Headless
        windowed_output=[bool]$WindowedOutput
        elapsed=$elapsed
        warmup_seconds=$Warmup
        render_fps=($after.frame_count-$before.frame_count)/$elapsed
        main_fps=($after.pacing.control_monitors.main.shown-$before.pacing.control_monitors.main.shown)/$elapsed
        main_skips=$after.pacing.control_monitors.main.skipped-$before.pacing.control_monitors.main.skipped
        main_repeats=$after.pacing.control_monitors.main.same_as_last-$before.pacing.control_monitors.main.same_as_last
        preview_fps=($after.pacing.control_monitors.preview.shown-$before.pacing.control_monitors.preview.shown)/$elapsed
        preview_skips=$after.pacing.control_monitors.preview.skipped-$before.pacing.control_monitors.preview.skipped
        cpu_cores=($cpuAfter-$cpuBefore)/$elapsed
        video_drops=(Video-Delta 'dropped_frames')
        gpu_frame_rate=(Video-Delta 'gpu_frames')/$elapsed
        downloaded_bytes=(Video-Delta 'downloaded_bytes')
        uploaded_bytes=(Video-Delta 'uploaded_bytes')
        gpu_before=$gpuBefore
        gpu_after=$gpuAfter
        monitor_parts_present=@($after.pacing.control_parts.name) -contains 'monitor pictures'
        physical_scanout_measured=$false
    }
    $summary|ConvertTo-Json -Depth 8|Set-Content (Join-Path $Output 'summary.json')
    $samples|ConvertTo-Json -Depth 12|Set-Content (Join-Path $Output 'samples.json')
    $summary|ConvertTo-Json -Depth 8
} finally {
    if($process -and !$process.HasExited){
        if($ownsApi){try{Command 'Shutdown';$null=$process.WaitForExit(5000)}catch{}}
        if(!$process.HasExited){Stop-Process -Id $process.Id}
    }
    $env:PATH=$oldPath
    # Windows known-folder APIs ignore APPDATA overrides. Remove our scratch
    # show from Recent, keeping other entries (including concurrent additions)
    # and restoring entries evicted by this test's launch.
    if(Test-Path -LiteralPath $recentFile){
        $now=@(Get-Content -Raw -LiteralPath $recentFile|ConvertFrom-Json)
        $restored=@(@($now+$recentBefore)|Where-Object {$_ -ne $show}|Select-Object -Unique -First 8)
        ConvertTo-Json -InputObject $restored|Set-Content -LiteralPath $recentFile
    }
}
