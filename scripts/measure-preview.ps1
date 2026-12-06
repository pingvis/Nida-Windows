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
    [switch]$WindowedOutput,
    [string]$VideoToAdd,
    [ValidateRange(1,1000)][int]$TargetFps,
    [ValidateRange(1,1000)][double]$MinimumRenderFps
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
if($VideoToAdd){$VideoToAdd=(Resolve-Path -LiteralPath $VideoToAdd).Path}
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
    Write-Verbose "Test app PID $($process.Id), isolated port $Port"
    $deadline=[DateTime]::UtcNow.AddSeconds(90)
    do {
        if($process.HasExited){throw "Test app exited: $($process.ExitCode)"}
        $listener=Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
        if($listener){
            if($process.Id -notin $listener.OwningProcess){throw 'API port does not belong to the test process.'}
            $ownsApi=$true
            try{$null=State;break}catch{if([DateTime]::UtcNow -gt $deadline){throw}}
        }
        if([DateTime]::UtcNow -gt $deadline){throw 'The test API did not start within 90 seconds.'}
        Start-Sleep -Milliseconds 250
    } while($true)
    if($TargetFps){Command @{ SetTargetFps=@{ fps=$TargetFps } }}
    if($WindowedOutput){Command 'CreateOutput'}
    $start=[DateTime]::UtcNow
    while(([DateTime]::UtcNow-$start).TotalSeconds -lt $Warmup){Start-Sleep -Milliseconds 500;if($process.HasExited){throw 'Test app exited during warmup'}}
    if(Get-ChildItem -LiteralPath (Join-Path $show '.varda') -Filter '*.not-loaded-*.json' -ErrorAction SilentlyContinue){throw 'Fixture failed to load; refuse a quarantined-show performance result.'}
    $gpuBefore=Gpu-Snapshot
    $before=State
    if($TargetFps -and $before.target_fps -ne $TargetFps){throw 'The requested target frame rate was not applied.'}
    $addedDeckId=$null
    $videoAddMs=$null
    if($VideoToAdd){
        $channels=@($before.mixer.channels)
        if($channels.Count -ne 1 -or !$channels[0].uuid -or @($channels[0].decks).Count -ne 0){
            throw 'The video-add fixture must start with one empty channel routed to program.'
        }
        $channelId=$channels[0].uuid
        if($before.mixer.main.program.Channel -ne $channelId){throw 'The empty channel must be the Main program source.'}
        $addWatch=[Diagnostics.Stopwatch]::StartNew()
        $body=@{ path=$VideoToAdd }|ConvertTo-Json -Compress
        $reply=Invoke-RestMethod "$url/channels/$channelId/decks/video" -Method Post -ContentType application/json -Body $body -TimeoutSec 10
        $addedDeckId=$reply.uuid
        if(!$addedDeckId){throw 'The add-video request returned no deck ID.'}
        do {
            $before=State
            $deck=$before.mixer.channels[0].decks|Where-Object uuid -eq $addedDeckId
            $playback=$deck.video_playback
            if($before.mixer.channels[0].active_deck_count -gt 0 -and $playback.playing -and !$playback.sound_only -and ($playback.delivery.gpu_frames -gt 0 -or $playback.position -gt 0)){break}
            if($addWatch.Elapsed.TotalSeconds -ge 15){throw 'The added video did not start playing.'}
            Start-Sleep -Milliseconds 75
        } while($true)
        $videoAddMs=$addWatch.Elapsed.TotalMilliseconds
    }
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
    if($addedDeckId){
        $deck=$after.mixer.channels[0].decks|Where-Object uuid -eq $addedDeckId
        if(!$deck.video_playback.playing -or $after.mixer.channels[0].active_deck_count -eq 0){
            throw 'The added video stopped rendering before measurement completed.'
        }
    }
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
        target_fps=$after.target_fps
        render_fps=($after.frame_count-$before.frame_count)/$elapsed
        ui_present_mean_ms=($after.pacing.control_parts|Where-Object name -eq 'ui present').mean_ms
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
    if($VideoToAdd){
        $summary.video_sha256=(Get-FileHash -LiteralPath $VideoToAdd -Algorithm SHA256).Hash
        $summary.video_add_to_playback_ms=$videoAddMs
        $summary.added_video_gpu_resident=$deck.video_playback.gpu_resident
        $summary.added_video_hardware_decode=$deck.video_playback.hardware_decode
    }
    if($MinimumRenderFps){
        $summary.minimum_render_fps=$MinimumRenderFps
        $summary.render_rate_passed=$summary.render_fps -ge $MinimumRenderFps
    }
    $summary|ConvertTo-Json -Depth 8|Set-Content (Join-Path $Output 'summary.json')
    $samples|ConvertTo-Json -Depth 12|Set-Content (Join-Path $Output 'samples.json')
    $summary|ConvertTo-Json -Depth 8
    if($MinimumRenderFps -and !$summary.render_rate_passed){
        throw ('Render rate {0:F2} FPS was below the {1:F2} FPS floor.' -f $summary.render_fps,$MinimumRenderFps)
    }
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
