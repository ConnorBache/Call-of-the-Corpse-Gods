param (
  [Parameter(Mandatory)][string]$Game,
  [Parameter(Mandatory)][string]$Evidence,
  [Parameter(Mandatory)][string]$GeneratorKey,
  [Parameter(Mandatory)][string]$GeneratorValue,
  [string]$ParalysisFixture,
  [string]$Expected
)

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory $Evidence | Out-Null
$save = Join-Path $Evidence 'windows-fresh-run.json'
if ($ParalysisFixture) { Copy-Item -LiteralPath $ParalysisFixture -Destination $save }
$profile = Join-Path $Evidence 'scratch-profile.json'
$appearance = Join-Path $Evidence 'scratch-appearance.json'
$replays = Join-Path $Evidence 'scratch-replays'
$exe = Join-Path $Game 'corpse-desktop.exe'
$bin = [System.IO.File]::ReadAllBytes($exe)
$pe = [BitConverter]::ToInt32($bin, 0x3c)
if ([BitConverter]::ToUInt16($bin, $pe + 24 + 68) -ne 2) { throw 'Packaged executable is not a Windows GUI application' }
if (Get-ChildItem $Game -Recurse -File | Where-Object { $_.Extension -in '.bat','.cmd','.ps1','.vbs','.lnk' }) { throw 'Unexpected launcher in the player ZIP' }
if (!(Test-Path (Join-Path $Game 'rooms-first/python/python.exe'))) { throw 'Missing private Python' }
if (!(Test-Path (Join-Path $Game 'rooms-first/game_bridge/generate.py'))) { throw 'Missing private generator' }

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CorpseWin {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hwnd, ref Point p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr info);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr info);
}
'@

function Capture-Client($hwnd, $path) {
  if ([CorpseWin]::GetForegroundWindow() -ne $hwnd) { throw 'Could not verify active game window before screenshot' }
  $r = [CorpseWin+Rect]::new()
  $p = [CorpseWin+Point]::new()
  if (![CorpseWin]::GetClientRect($hwnd,[ref]$r) -or ![CorpseWin]::ClientToScreen($hwnd,[ref]$p)) {
    throw 'Cannot locate SDL client area'
  }
  $width = $r.Right - $r.Left
  $height = $r.Bottom - $r.Top
  if ($width -lt 640 -or $height -lt 360) { throw "Unusable game window size: ${width}x${height}" }
  $bmp = [System.Drawing.Bitmap]::new($width,$height)
  try {
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    try {
      $graphics.CopyFromScreen($p.X,$p.Y,0,0,$bmp.Size)
    } finally {
      $graphics.Dispose()
    }
    $colors = [System.Collections.Generic.HashSet[int]]::new()
    for ($y=5; $y -lt $height; $y+=11) {
      for ($x=5; $x -lt $width; $x+=11) {
        [void]$colors.Add($bmp.GetPixel($x,$y).ToArgb())
      }
    }
    if ($colors.Count -lt 24) { throw 'Screenshot appears to be blank or obscured' }
    $bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Png)
  } finally {
    $bmp.Dispose()
  }
}

$start = [System.Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute = $false
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.WorkingDirectory = $Game
# Explicit seed/save and profile; no developer tools or existing save in use.
foreach ($arg in @('--seed','0-1-2:4','--save',$save,'--profile',$profile,'--appearance',$appearance,'--replay-dir',$replays)) {
  $start.ArgumentList.Add($arg)
}
$priorPath = $env:Path
try {
    # Do not let a globally installed Python accidentally make this test pass.
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    if (!$ParalysisFixture) {
      $start.Environment['CORPSE_ROOMS_FIRST_PYTHON'] = Join-Path $Evidence 'no-python.exe'
      $start.Environment['CORPSE_ROOMS_FIRST_SCRIPT'] = Join-Path $Evidence 'no-generator.py'
    }
    $process = [System.Diagnostics.Process]::Start($start)
} finally {
    $env:Path = $priorPath
}
$outTask = $process.StandardOutput.ReadToEndAsync()
$errTask = $process.StandardError.ReadToEndAsync()
try {
    $end = [DateTime]::UtcNow.AddSeconds(40)
    do {
      Start-Sleep -Milliseconds 300
      $process.Refresh()
      if ($process.HasExited) { throw "Game exited before its title window: $($process.ExitCode)" }
      $hwnd = $process.MainWindowHandle
    } until (($hwnd -ne 0 -and $process.MainWindowTitle -ceq 'CALL OF THE CORPSE GODS') -or ([DateTime]::UtcNow -ge $end))
    if ($hwnd -eq 0 -or $process.MainWindowTitle -cne 'CALL OF THE CORPSE GODS') { throw 'No title window' }
    $shell = New-Object -ComObject WScript.Shell
    [void]$shell.AppActivate($process.Id)
    [void][CorpseWin]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 500
    Capture-Client $hwnd (Join-Path $Evidence 'Windows main menu.png')
    if ($ParalysisFixture) {
      $expect = Get-Content -Raw $Expected | ConvertFrom-Json
      $reader = Join-Path $PSScriptRoot 'read-native-smoke-save.py'
      # The title hotkey C selects Continue without replacing the fixture.
      [CorpseWin]::keybd_event(67,46,0,[UIntPtr]::Zero)
      Start-Sleep -Milliseconds 120
      [CorpseWin]::keybd_event(67,46,2,[UIntPtr]::Zero)
      Start-Sleep -Milliseconds 850
      $before = (python $reader $save) | ConvertFrom-Json
      if ($LASTEXITCODE -ne 0 -or $before.tick -ne $expect.initial -or $process.HasExited) { throw 'Could not load the prepared paralysis scenario' }
      Capture-Client $hwnd (Join-Path $Evidence 'Windows paralysis prompt.png')
      [CorpseWin]::keybd_event(32,57,0,[UIntPtr]::Zero)
      Start-Sleep -Milliseconds 110
      [CorpseWin]::keybd_event(32,57,2,[UIntPtr]::Zero)
      $end = [DateTime]::UtcNow.AddSeconds(25)
      do {
        Start-Sleep -Milliseconds 400
        $after = (python $reader $save) | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or $process.HasExited) { throw 'Paralysis scenario exited or save became unreadable' }
      } until ($after.tick -ge $expect.clear -or [DateTime]::UtcNow -ge $end)
      if ($after.tick -ne $expect.clear -or $after.status -cne 'playing' -or $after.wait_receipts -lt 2) {
        throw "One Space did not clear paralysis at the expected turn: got $($after.tick), expected $($expect.clear)"
      }
      Start-Sleep -Milliseconds 600
      $still = (python $reader $save) | ConvertFrom-Json
      if ($still.tick -ne $expect.clear) { throw 'Automatic wait did not stop after recovery' }
      Capture-Client $hwnd (Join-Path $Evidence 'Windows paralysis cleared.png')
      [CorpseWin]::keybd_event(39,77,1,[UIntPtr]::Zero)
      Start-Sleep -Milliseconds 110
      [CorpseWin]::keybd_event(39,77,3,[UIntPtr]::Zero)
      $end = [DateTime]::UtcNow.AddSeconds(12)
      do {
        Start-Sleep -Milliseconds 250
        $moved = (python $reader $save) | ConvertFrom-Json
      } until ($moved.tick -gt $expect.clear -or [DateTime]::UtcNow -ge $end)
      if ($moved.tick -ne $expect.clear+1 -or $moved.move_receipts -lt 1) { throw 'Player could not move after recovering' }
      Write-Host "Verified Windows paralysis escape: one Space, wait $($expect.initial) -> $($expect.clear), moved at $($moved.tick)"
      [ordered]@{source='packaged Windows GUI executable'; initial_tick=$expect.initial; tick_after_one_space=$after.tick; wait_receipts=$after.wait_receipts; tick_after_move=$moved.tick; move_receipts=$moved.move_receipts; save_sha256=$moved.save_sha256} |
        ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $Evidence 'windows-smoke.json')
      return
    }
    # Click the actual Descend button inside the shared 1280x800 title canvas.
    # Use screen coordinates and physical mouse down/up, not WScript SendKeys.
    $client = [CorpseWin+Rect]::new()
    $origin = [CorpseWin+Point]::new()
    if (![CorpseWin]::GetClientRect($hwnd,[ref]$client) -or ![CorpseWin]::ClientToScreen($hwnd,[ref]$origin)) {
      throw 'Could not locate Descend button'
    }
    $scale = [Math]::Min(($client.Right-$client.Left)/1280.0,($client.Bottom-$client.Top)/800.0)
    $clickX = $origin.X + [int](($client.Right-$client.Left - 1280*$scale)/2 + 894*$scale)
    $clickY = $origin.Y + [int](($client.Bottom-$client.Top - 800*$scale)/2 + 685*$scale)
    if (![CorpseWin]::SetCursorPos($clickX,$clickY)) { throw 'Could not point to Descend' }
    Start-Sleep -Milliseconds 120
    [CorpseWin]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
    [CorpseWin]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 600
    Capture-Client $hwnd (Join-Path $Evidence 'Windows after pressing Descend.png')
    $end = [DateTime]::UtcNow.AddSeconds(110)
    do {
      Start-Sleep -Milliseconds 400
      $process.Refresh()
      if ($process.HasExited) { throw "Game exited before generating the new run: $($process.ExitCode)" }
    } until ((Test-Path $save) -or ([DateTime]::UtcNow -ge $end))
    if (!(Test-Path $save)) {
      Capture-Client $hwnd (Join-Path $Evidence 'Windows failed descent.png')
      throw 'No autosave after clicking Descend in the real packaged game'
    }
    $saveReader = Join-Path $PSScriptRoot 'read-native-smoke-save.py'
    $savedJson = python $saveReader $save
    if ($LASTEXITCODE -ne 0) { throw 'Could not verify generated native save' }
    $saved = $savedJson | ConvertFrom-Json
    if ($saved.session -cne 'genuine' -or $saved.status -cne 'playing') { throw 'New run is not a live genuine save' }
    $actual = $saved.$GeneratorKey
    if ("$actual" -cne $GeneratorValue) { throw "Unexpected generator marker ${GeneratorKey}: $actual" }
    if ($GeneratorKey -ceq 'roomsFirstFeatureDensityBirth' -and $saved.floor1_nonvent_features -notin @(2,3)) { throw "The new floor 1 did not generate two or three non-vent features: $($saved.floor1_nonvent_features)" }
    if ($saved.floor1_terrain_cells -ne 2291) { throw "Starting floor did not load the 79x29 rooms-first terrain" }
    if (!$process.Responding) { throw 'SDL window stopped responding' }
    Start-Sleep -Milliseconds 500
    $menuCapture = Join-Path $Evidence 'Windows main menu.png'
    $gameCapture = Join-Path $Evidence 'Windows fresh rooms-first run.png'
    Capture-Client $hwnd $gameCapture
    if ((Get-FileHash $menuCapture).Hash -eq (Get-FileHash $gameCapture).Hash) { throw 'Gameplay screenshot did not differ from the title' }
    $initialTick = [int]$saved.tick
    [void][CorpseWin]::SetForegroundWindow($hwnd)
    if ([CorpseWin]::GetForegroundWindow() -ne $hwnd) { throw 'Game lost foreground focus before Wait' }
    [CorpseWin]::keybd_event(190,52,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
    [CorpseWin]::keybd_event(190,52,2,[UIntPtr]::Zero)
    $end = [DateTime]::UtcNow.AddSeconds(12)
    do {
      Start-Sleep -Milliseconds 350
      $afterJson = python $saveReader $save
      if ($LASTEXITCODE -ne 0) { throw 'Could not verify native Wait receipt' }
      $after = $afterJson | ConvertFrom-Json
    } until ([int]$after.tick -gt $initialTick -or [DateTime]::UtcNow -ge $end)
    if ([int]$after.tick -le $initialTick) { throw 'Wait input did not advance the generated run' }
    # The parser hashes the exact byte snapshot from which it verified the
    # journal. Reopening the live journal can race Windows' save-file lock.
    if ($after.save_sha256 -notmatch '^[0-9a-f]{64}$' -or [int]$after.wait_receipts -lt 1) {
      throw 'Native Wait did not produce a verified save journal receipt'
    }
    Write-Host "Verified Windows fresh descent and Wait: $initialTick -> $($after.tick)"
    [ordered]@{source='packaged Windows GUI executable'; marker=$GeneratorKey; generator=$actual; save_sha256=$after.save_sha256; seed=$saved.seed; session=$saved.session; initial_tick=$initialTick; tick_after_wait=[int]$after.tick; wait_receipts=[int]$after.wait_receipts} |
      ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $Evidence 'windows-smoke.json')
} finally {
    if (!$process.HasExited) {
      if (!$process.CloseMainWindow() -or !$process.WaitForExit(3500)) { $process.Kill() }
    }
    $out = $outTask.GetAwaiter().GetResult()
    $err = $errTask.GetAwaiter().GetResult()
    $out | Set-Content -Encoding utf8 (Join-Path $Evidence 'windows-game-stdout.txt')
    $err | Set-Content -Encoding utf8 (Join-Path $Evidence 'windows-game-stderr.txt')
    if ($out) { Write-Host $out }
    if ($err) { Write-Host $err }
    $process.Dispose()
}
