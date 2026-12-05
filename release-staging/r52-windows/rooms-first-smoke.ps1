param (
  [Parameter(Mandatory)][string]$Game,
  [Parameter(Mandatory)][string]$Evidence,
  [Parameter(Mandatory)][string]$GeneratorKey,
  [Parameter(Mandatory)][string]$GeneratorValue
)

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory $Evidence | Out-Null
$save = Join-Path $Evidence 'windows-fresh-run.json'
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
$start.UseShellExecute = $true
$start.WorkingDirectory = $Game
# Explicit seed/save and profile; no developer tools or existing save in use.
foreach ($arg in @('--seed','0-1-2:4','--save',$save,'--profile',$profile,'--appearance',$appearance,'--replay-dir',$replays)) {
  $start.ArgumentList.Add($arg)
}
$priorPath = $env:Path
try {
    # Do not let a globally installed Python accidentally make this test pass.
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    $process = [System.Diagnostics.Process]::Start($start)
} finally {
    $env:Path = $priorPath
}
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
    $shell.SendKeys('{ENTER}')
    $end = [DateTime]::UtcNow.AddSeconds(180)
    do {
      Start-Sleep -Milliseconds 400
      $process.Refresh()
      if ($process.HasExited) { throw "Game exited before generating the new run: $($process.ExitCode)" }
    } until ((Test-Path $save) -or ([DateTime]::UtcNow -ge $end))
    if (!(Test-Path $save)) { throw 'No autosave after starting a real game from the title' }
    $saveReader = Join-Path $PSScriptRoot 'read-native-smoke-save.py'
    $savedJson = python $saveReader $save
    if ($LASTEXITCODE -ne 0) { throw 'Could not verify generated native save' }
    $saved = $savedJson | ConvertFrom-Json
    if ($saved.session -cne 'genuine' -or $saved.status -cne 'playing') { throw 'New run is not a live genuine save' }
    $actual = $saved.$GeneratorKey
    if ("$actual" -cne $GeneratorValue) { throw "Unexpected generator marker ${GeneratorKey}: $actual" }
    if ($saved.floor1_terrain_cells -ne 2291) { throw "Starting floor did not load the 79x29 rooms-first terrain" }
    if (!$process.Responding) { throw 'SDL window stopped responding' }
    Start-Sleep -Milliseconds 500
    $menuCapture = Join-Path $Evidence 'Windows main menu.png'
    $gameCapture = Join-Path $Evidence 'Windows fresh rooms-first run.png'
    Capture-Client $hwnd $gameCapture
    if ((Get-FileHash $menuCapture).Hash -eq (Get-FileHash $gameCapture).Hash) { throw 'Gameplay screenshot did not differ from the title' }
    $initialTick = [int]$saved.tick
    $shell.SendKeys('.')
    $end = [DateTime]::UtcNow.AddSeconds(12)
    do {
      Start-Sleep -Milliseconds 350
      $afterJson = python $saveReader $save
      if ($LASTEXITCODE -ne 0) { throw 'Could not verify native Wait receipt' }
      $after = $afterJson | ConvertFrom-Json
    } until ([int]$after.tick -gt $initialTick -or [DateTime]::UtcNow -ge $end)
    if ([int]$after.tick -le $initialTick) { throw 'Wait input did not advance the generated run' }
    [ordered]@{source='packaged Windows GUI executable'; marker=$GeneratorKey; generator=$actual; save_sha256=(Get-FileHash $save).Hash; seed=$saved.seed; session=$saved.session; initial_tick=$initialTick; tick_after_wait=[int]$after.tick} |
      ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $Evidence 'windows-smoke.json')
} finally {
    if (!$process.HasExited) {
      if (!$process.CloseMainWindow() -or !$process.WaitForExit(3500)) { $process.Kill() }
    }
    $process.Dispose()
}
