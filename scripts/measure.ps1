# Resource measurement for the release build.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\measure.ps1 [-Exe target\release\mypad.exe]
param([string]$Exe = "$PSScriptRoot\..\target\release\mypad.exe", [int]$Runs = 10)
$ErrorActionPreference = 'Stop'
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@

function Start-MyPad([string]$data) {
    $env:MYPAD_DATA_DIR = $data
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Exe -PassThru -WindowStyle Minimized
    while ($p.MainWindowHandle -eq 0) { Start-Sleep -Milliseconds 5; $p.Refresh() }
    $sw.Stop()
    Remove-Item Env:\MYPAD_DATA_DIR
    return @{ Proc = $p; Ms = $sw.Elapsed.TotalMilliseconds }
}

function Stop-MyPad($p) {
    [W]::PostMessageW($p.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    $p.WaitForExit(10000) | Out-Null
}

function Mem($p) {
    Start-Sleep -Seconds 3; $p.Refresh()
    "{0:N1} MiB working set, {1:N1} MiB private commit" -f ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB)
}

$root = Join-Path $env:TEMP "mypad-measure-$PID"
Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue

# Startup time (warm), blank profile each time
$times = @()
for ($i = 0; $i -lt $Runs; $i++) {
    $d = Join-Path $root "start$i"
    $r = Start-MyPad $d
    $times += $r.Ms
    Stop-MyPad $r.Proc
}
$sorted = $times | Sort-Object
"startup to window: median {0:N0} ms, max {1:N0} ms ({2} runs)" -f $sorted[[int]($Runs / 2)], $sorted[-1], $Runs

# Blank memory
$r = Start-MyPad (Join-Path $root "blank")
"blank: " + (Mem $r.Proc)
Stop-MyPad $r.Proc

# 30 drafts x 50 KiB, every tab visited
$d = Join-Path $root "drafts30"
$line = "MyPad 测试文本 lorem ipsum dolor sit amet **bold** `code` 1234567890`r`n"
$body = ($line * [math]::Ceiling(51200 / [Text.Encoding]::UTF8.GetByteCount($line)))
$tabs = @()
for ($i = 0; $i -lt 30; $i++) {
    $id = "bench-$i"
    New-Item -ItemType Directory -Force (Join-Path $d "drafts\$id") | Out-Null
    [IO.File]::WriteAllText((Join-Path $d "drafts\$id\content.md"), "# Draft $i`r`n" + $body, [Text.UTF8Encoding]::new($false))
    $tabs += @{ id = $id; markdown = $true }
}
@{ tabs = $tabs; active = 0 } | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $d "session.json") -Encoding ascii
$r = Start-MyPad $d
for ($i = 0; $i -lt 30; $i++) { [W]::SendMessageW($r.Proc.MainWindowHandle, 0x0111, [IntPtr]109, [IntPtr]::Zero) | Out-Null }
"30 drafts visited: " + (Mem $r.Proc)
Stop-MyPad $r.Proc

Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
