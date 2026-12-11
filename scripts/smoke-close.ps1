# Closing check: launches the release build, closes its window the way the
# Close button and Alt+F4 do, and verifies that the process really exits.
#
#   npm run tauri build
#   npm run smoke:close                       # 10 rounds by default
#   npm run smoke:close -- -Iterations 30
#
# Odd rounds close through the window (WM_CLOSE to the main window), even
# rounds through taskkill without /F, which asks every top-level window of the
# process to close. Each round waits up to -TimeoutSeconds for the process to
# exit; one round that does not exit fails the whole run.
#
# Do not run it while another SpecPanel instance is open: the script refuses
# to start in that case rather than closing yours.
#
# Windows PowerShell 5.1 reads BOM-less scripts as the system ANSI code page,
# so comments and messages are ASCII on purpose.
param(
  [string]$Exe = "target/release/specpanel.exe",
  [int]$Iterations = 10,
  [int]$TimeoutSeconds = 30
)

if ($Iterations -lt 1) { throw "-Iterations must be at least 1" }
if (-not (Test-Path $Exe)) { throw "not found: $Exe (run 'npm run tauri build' first)" }
$running = @(Get-Process specpanel -ErrorAction SilentlyContinue)
if ($running.Count -gt 0) {
  throw "SpecPanel is already running (pid $($running.Id -join ',')). Close it first."
}
$Exe = (Resolve-Path $Exe).Path

$failed = 0
$slowest = 0.0
for ($i = 1; $i -le $Iterations; $i++) {
  $process = Start-Process -FilePath $Exe -PassThru
  Start-Sleep -Seconds 5
  $process.Refresh()
  $how = if ($i % 2 -eq 1) { "window close" } else { "taskkill" }
  if ($i % 2 -eq 1) { [void]$process.CloseMainWindow() } else { taskkill /IM specpanel.exe | Out-Null }

  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $TimeoutSeconds -and -not $process.HasExited) {
    Start-Sleep -Milliseconds 250
  }
  $elapsed = [math]::Round($clock.Elapsed.TotalSeconds, 1)
  if ($process.HasExited) {
    $slowest = [math]::Max($slowest, $elapsed)
    $verdict = if ($process.ExitCode -eq 0) { "ok" } else { "FAILED (exit code $($process.ExitCode))" }
    if ($process.ExitCode -ne 0) { $failed += 1 }
    "round $i of $Iterations  closed by $how  exited after ${elapsed}s  $verdict"
  } else {
    $failed += 1
    "round $i of $Iterations  closed by $how  FAILED: still running after ${TimeoutSeconds}s"
    $process.Kill()
    Start-Sleep -Seconds 2
  }
}

"summary: $Iterations rounds, $failed failed, slowest exit ${slowest}s"
if ($failed -gt 0) { exit 1 }
