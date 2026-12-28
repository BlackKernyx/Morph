# Explicit Windows 11 smoke test. Run in a throwaway test session.
param([string]$Exe = "$PSScriptRoot\..\..\morph.exe", [switch]$InteractivePreview, [switch]$DragCheck, [switch]$PanelCheck)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path
if (Get-Process -Name morph -ErrorAction SilentlyContinue) { throw 'Exit Morph before the isolated test.' }
$old = $env:MORPH_HOME
$report = Join-Path $env:TEMP ("Morph-test-" + [guid]::NewGuid())
$env:MORPH_HOME = $report
$app = $null
try {
    New-Item -ItemType Directory -Path $report | Out-Null
    Add-Type -AssemblyName System.Drawing
    $sample = Join-Path $report "image with space.png"
    $bmp = [System.Drawing.Bitmap]::new(120,60)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Magenta)
    $bmp.Save($sample, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
    foreach ($kind in 'plain','preview') {
        $png = Join-Path $report "$kind.png"
        $arg = '--render pill-toast "' + $png + '" ru'
        if ($kind -eq 'preview') { $arg += ' "image=' + $sample + '"' }
        $run = Start-Process -FilePath $Exe -ArgumentList $arg -PassThru -Wait
        if ($run.ExitCode -ne 0 -or !(Test-Path $png)) { throw "Render failed: $kind" }
        $out = [System.Drawing.Bitmap]::new($png)
        $hits = 0
        for ($x=0; $x -lt $out.Width; $x+=2) {
            for ($y=0; $y -lt $out.Height; $y+=2) {
                $c = $out.GetPixel($x,$y)
                if ($c.R -gt 230 -and $c.B -gt 230 -and $c.G -lt 30) { $hits++ }
            }
        }
        $out.Dispose()
        if ($kind -eq 'plain') { $base = $hits }
        elseif ($hits -lt ($base + 20)) { throw "Image pixels missing from toast: $report" }
    }
    Set-Content -Encoding ascii -Path "$report\config.toml" -Value "[general]`nwelcomed=true`n[search]`ndesktop=true"
    if ($DragCheck) {
        Add-Type -AssemblyName System.Windows.Forms
        $monitor = [System.Windows.Forms.Screen]::PrimaryScreen.DeviceName
        $second = Join-Path $report 'second.png'
        Copy-Item -LiteralPath $sample -Destination $second
        $items = @(
            @{loose=$true; monitor=$monitor; x=24; y=100; title='First'; items=@($sample)}
            @{loose=$true; monitor=$monitor; x=24; y=212; title='Second'; items=@($second)}
        )
        $desk = @{active=0; modes=@(@{name='Test'; groups=$items})}
        $utf = New-Object System.Text.UTF8Encoding($false)
        [IO.File]::WriteAllText("$report\desktop.json",($desk | ConvertTo-Json -Depth 8),$utf)
        Set-Content -Encoding ascii -Path "$report\desktop-v4.flag" -Value 4
        Add-Content -Encoding ascii -Path "$report\config.toml" -Value "snap=false`ntile_scale=100"
    }
    if ($InteractivePreview) {
        Write-Host 'Select NO in the startup dialog to test a normal preview. Do not select Yes.'
        $app = Start-Process -FilePath $Exe -PassThru
        if ($DragCheck) { [void](Read-Host 'Choose No in Morph, then press Enter here') }
        $deadline = (Get-Date).AddSeconds(60)
        while (!$DragCheck -and !(Test-Path "$report\desktop.json") -and !$app.HasExited -and (Get-Date) -lt $deadline) {
            Start-Sleep -Milliseconds 250
            if (Test-Path "$report\taskbar.txt") { throw 'Replacement was selected instead of preview' }
        }
    } else {
        $app = Start-Process -FilePath $Exe -ArgumentList '--safe' -PassThru
    }
    Start-Sleep -Seconds 7
    if ($app.HasExited) { throw "Morph closed on startup ($($app.ExitCode)). Check $report." }
    if ((Test-Path "$report\live-v4.flag") -or (Test-Path "$report\taskbar.txt") -or (Test-Path "$report\desktop-visible.flag")) { throw 'Unexpected takeover marker' }
    Add-Type -AssemblyName System.Windows.Forms
    if (!(Test-Path "$report\desktop.json")) { throw "Desktop model not created" }
    Add-Type 'public class MorphProbe { [System.Runtime.InteropServices.DllImport("user32.dll", CharSet=System.Runtime.InteropServices.CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder b, int n); [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool EnumWindows(System.Func<System.IntPtr,System.IntPtr,bool> cb, System.IntPtr p); [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint pid); }'
    $script:layers = 0
    $script:handles = @()
    [void][MorphProbe]::EnumWindows({
        param($h,$ignored)
        [uint32]$owner = 0
        [void][MorphProbe]::GetWindowThreadProcessId($h,[ref]$owner)
        if ($owner -eq $app.Id) {
            $name = [System.Text.StringBuilder]::new(128)
            [void][MorphProbe]::GetClassName($h,$name,128)
            if ($name.ToString() -eq "MorphWorkspaceV3") { $script:layers++; $script:handles += $h }
        }
        return $true
    }, [IntPtr]::Zero)
    if ($script:layers -ne [System.Windows.Forms.Screen]::AllScreens.Count) { throw "Unexpected layer count: $script:layers" }
    if ($DragCheck) {
        [void](Read-Host 'Click first tile, Ctrl-click second. Drag either 150 px right on the same screen. Press Enter here')
        if ($app.HasExited) { throw 'Morph exited during drag' }
        foreach ($h in $script:handles) {
            [uint32]$owner = 0
            [void][MorphProbe]::GetWindowThreadProcessId($h,[ref]$owner)
            if ($owner -ne $app.Id) { throw 'Desktop window lost during drag' }
        }
        $after = (Get-Content -Raw -Encoding UTF8 "$report\desktop.json" | ConvertFrom-Json).modes[0].groups
        if ($after.Count -ne 2 -or $after[0].x -le 40 -or $after[1].x -ne $after[0].x -or ($after[1].y - $after[0].y) -ne 112) { throw 'Multi-drag coordinates did not persist' }
        if ($after[0].items[0] -ne $sample -or $after[1].items[0] -ne $second -or !(Test-Path $sample) -or !(Test-Path $second)) { throw 'Unexpected change to references' }
        Write-Output 'Both positions saved. Window handles and file references retained.'
    }
    if ($PanelCheck) {
        foreach ($style in 'Islands','Unified') {
            $expected = if ($style -eq 'Islands') { 'false' } else { 'true' }
            [void](Read-Host "Settings > Bar: select $style. Check search, clock, bell, sound, Wi-Fi and language. Press Enter here")
            Start-Sleep -Milliseconds 800
            if ($app.HasExited) { throw 'Shell exited during style change' }
            $cfg = Get-Content -Raw -Encoding UTF8 "$report\config.toml"
            if ($cfg -notmatch "(?m)^unified\s*=\s*$expected\s*$") { throw "Style not saved: $style" }
            Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait
            if (!$app.WaitForExit(10000)) { throw 'Shell did not exit' }
            $app = Start-Process -FilePath $Exe -ArgumentList '--safe' -PassThru
            Start-Sleep -Seconds 5
            if ($app.HasExited -or (Test-Path "$report\live-v4.flag") -or (Test-Path "$report\taskbar.txt") -or (Test-Path "$report\desktop-visible.flag")) { throw 'Unsafe or failed restart' }
            if ((Read-Host "Is $style still active after restart, with correct popup positions? [y/N]") -ne 'y') { throw "Manual validation failed: $style" }
        }
    }
    Write-Output 'Process is running. Safe mode has no takeover markers. UI still needs manual validation.'
} finally {
    if ($app -and -not $app.HasExited) {
        Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait
        if (-not $app.WaitForExit(10000)) { Write-Warning 'No graceful exit. Check this test process manually.' }
    }
    $env:MORPH_HOME = $old
    Write-Output "Test data: $report"
}
