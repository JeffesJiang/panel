# S2 check with REAL system input: verifies that the custom title bar behaves
# like a system one when dragged (plain drag, Aero Snap to the top and to the
# left edge, restore by dragging down, un-snap by dragging away).
#
# OPT-IN. This script takes over the physical mouse cursor for about ten
# seconds. Run it only when you are not using the mouse:
#
#   npm run tauri build
#   ./target/release/specpanel.exe &
#   npm run smoke:input
#
# Safety: before every mouse press it checks that the point under the cursor
# really is covered by the SpecPanel window, otherwise it aborts without
# pressing anything. The cursor is put back where it was afterwards.
#
# Comments are ASCII on purpose: Windows PowerShell 5.1 reads BOM-less scripts
# as the system ANSI code page, which breaks on UTF-8 Chinese text.
#
# STATUS: the safety guards have been exercised (they aborted twice as
# designed); the drag phase itself has NOT been run to completion yet.
param(
  [string]$ProcessName = "specpanel",
  [int]$DwellMs = 700
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class InputWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT pt);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT pt);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr hWnd, uint flags);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hWnd, uint cmd);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int index);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
}
"@
[InputWin]::SetProcessDPIAware() | Out-Null

$LEFTDOWN = 0x0002; $LEFTUP = 0x0004
# SM_XVIRTUALSCREEN .. SM_CYVIRTUALSCREEN (all in physical pixels).
$screenX = [InputWin]::GetSystemMetrics(76); $screenY = [InputWin]::GetSystemMetrics(77)
$screenW = [InputWin]::GetSystemMetrics(78); $screenH = [InputWin]::GetSystemMetrics(79)

function Fail($message) { throw $message }
function Get-Rect($h) { $r = New-Object InputWin+RECT; [InputWin]::GetWindowRect($h, [ref]$r) | Out-Null; $r }
function Root-At([int]$x, [int]$y) {
  $p = New-Object InputWin+POINT; $p.X = $x; $p.Y = $y
  [InputWin]::GetAncestor([InputWin]::WindowFromPoint($p), 2)
}
# Refuse to press the mouse unless SpecPanel itself is the top-most window under the cursor.
# (Not "has keyboard focus": we deliberately do not steal focus from whatever else is open.)
function Assert-Safe($h, [int]$x, [int]$y, $what) {
  if ((Root-At $x $y) -ne $h) { Fail "aborted before '$what': the point ($x,$y) is not covered by the SpecPanel window" }
}
function Move-To([int]$x0, [int]$y0, [int]$x1, [int]$y1, [int]$steps, [int]$delay) {
  for ($i = 1; $i -le $steps; $i++) {
    $t = $i / $steps
    [InputWin]::SetCursorPos([int]($x0 + ($x1 - $x0) * $t), [int]($y0 + ($y1 - $y0) * $t)) | Out-Null
    Start-Sleep -Milliseconds $delay
  }
}
# Press on the title bar, move by (dx, dy), dwell, release.
function Drag-TitleBar($h, [int]$dx, [int]$dy, [int]$dwell) {
  $r = Get-Rect $h
  $x0 = $r.Left + 400; $y0 = $r.Top + 20
  Assert-Safe $h $x0 $y0 "drag start"
  [InputWin]::SetCursorPos($x0, $y0) | Out-Null
  Start-Sleep -Milliseconds 120
  Assert-Safe $h $x0 $y0 "drag press"
  [InputWin]::mouse_event($LEFTDOWN, 0, 0, 0, [UIntPtr]::Zero)
  try {
    Move-To $x0 $y0 ($x0 + $dx) ($y0 + $dy) 25 14
    Start-Sleep -Milliseconds $dwell
  } finally {
    [InputWin]::mouse_event($LEFTUP, 0, 0, 0, [UIntPtr]::Zero)
  }
  Start-Sleep -Milliseconds 700
}

$process = Get-Process -Name $ProcessName -ErrorAction Stop |
  Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1
if (-not $process) { Fail "main window of $ProcessName not found (start the app first)" }
$h = $process.MainWindowHandle
if ([InputWin]::IsIconic($h)) { [InputWin]::ShowWindow($h, 9) | Out-Null; Start-Sleep -Milliseconds 400 }

# Put the window in a known place (centered) and on top of the z-order, without activating it.
# SWP_NOSIZE | SWP_NOACTIVATE = 0x13 when moving; SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE for z-order.
$size = Get-Rect $h
$width = $size.Right - $size.Left; $height = $size.Bottom - $size.Top
[InputWin]::SetWindowPos($h, [IntPtr]::Zero, $screenX + [int](($screenW - $width) / 2), $screenY + [int](($screenH - $height) / 2), 0, 0, 0x13) | Out-Null
[InputWin]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x13) | Out-Null
[InputWin]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x13) | Out-Null
Start-Sleep -Milliseconds 400

# Static Alt+Tab eligibility: a normal top-level window (not a tool window, not owner-dependent).
$ex = [int64][InputWin]::GetWindowLongPtr($h, -20)
$owner = [InputWin]::GetWindow($h, 4)
"static: exstyle=0x{0:X} toolwindow={1} noactivate={2} owner={3}" -f $ex, [bool]($ex -band 0x80), [bool]($ex -band 0x08000000), ($owner -ne [IntPtr]::Zero)

$saved = New-Object InputWin+POINT
[InputWin]::GetCursorPos([ref]$saved) | Out-Null
$results = [ordered]@{}

try {
  # A: plain drag moves the window by the cursor delta.
  $before = Get-Rect $h
  Drag-TitleBar $h 300 200 150
  $after = Get-Rect $h
  $movedX = $after.Left - $before.Left; $movedY = $after.Top - $before.Top
  $results["A_drag_moves_window"] = @{ delta = @($movedX, $movedY); expected = @(300, 200); pass = ([Math]::Abs($movedX - 300) -le 3 -and [Math]::Abs($movedY - 200) -le 3) }

  # B: drag to the top edge -> Aero Snap maximize.
  $r = Get-Rect $h
  $x0 = $r.Left + 400; $y0 = $r.Top + 20
  Drag-TitleBar $h ([int](($screenX + $screenW / 2) - $x0)) ($screenY - $y0) $DwellMs
  $max = Get-Rect $h
  $results["B_drag_to_top_maximizes"] = @{ rect = @($max.Left, $max.Top, ($max.Right - $max.Left), ($max.Bottom - $max.Top)); pass = (($max.Right - $max.Left) -ge $screenW -and ($max.Bottom - $max.Top) -ge $screenH) }

  # C: drag down from a maximized window -> restores and follows the cursor.
  Drag-TitleBar $h 200 300 150
  $restored = Get-Rect $h
  $results["C_drag_down_restores"] = @{ rect = @($restored.Left, $restored.Top, ($restored.Right - $restored.Left), ($restored.Bottom - $restored.Top)); pass = (($restored.Right - $restored.Left) -lt $screenW -and $restored.Top -gt ($screenY + 20)) }

  # D: drag to the left edge -> snaps to the left half.
  $r = Get-Rect $h
  $x0 = $r.Left + 400; $y0 = $r.Top + 20
  Drag-TitleBar $h ($screenX - $x0) ([int]($screenY + $screenH / 2 - $y0)) $DwellMs
  $left = Get-Rect $h
  $results["D_drag_to_left_snaps_half"] = @{ rect = @($left.Left, $left.Top, ($left.Right - $left.Left), ($left.Bottom - $left.Top)); pass = ([Math]::Abs($left.Left - $screenX) -le 3 -and [Math]::Abs(($left.Right - $left.Left) - ($screenW / 2)) -le 6) }

  # E: drag a snapped window away -> back to its normal size.
  Drag-TitleBar $h 500 250 150
  $unsnap = Get-Rect $h
  $results["E_drag_away_unsnaps"] = @{ rect = @($unsnap.Left, $unsnap.Top, ($unsnap.Right - $unsnap.Left), ($unsnap.Bottom - $unsnap.Top)); pass = ([Math]::Abs(($unsnap.Right - $unsnap.Left) - $width) -le 6) }
} finally {
  [InputWin]::SetCursorPos($saved.X, $saved.Y) | Out-Null
}

$failed = 0
foreach ($name in $results.Keys) {
  $item = $results[$name]
  if (-not $item.pass) { $failed++ }
  "{0}  {1}  {2}" -f $(if ($item.pass) { "PASS" } else { "FAIL" }), $name, (($item.GetEnumerator() | Where-Object { $_.Key -ne "pass" } | ForEach-Object { "$($_.Key)=$($_.Value -join ',')" }) -join " ")
}
"screen=${screenW}x${screenH} failed=$failed"
if ($failed -gt 0) { exit 1 }
