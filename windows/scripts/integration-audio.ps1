# SPDX-License-Identifier: GPL-3.0-or-later
# Checks on real Windows audio that every app is muted and opened together. It needs a
# virtual cable as the default input and output, and records only a test tone.
param([string]$MicMute, [string]$Probe)
$ErrorActionPreference = 'Stop'
$MicMute = (Resolve-Path $MicMute).Path
$work = Join-Path ([IO.Path]::GetTempPath()) "micmute-$PID"
New-Item -ItemType Directory $work | Out-Null
foreach ($name in 'tone', 'first', 'second', 'late') { Copy-Item $Probe "$work\$name.exe" }
$env:MICMUTE_SETTINGS_FILE = "$work\settings.json"
$env:LOCALAPPDATA = "$work\local"
$script:failed = 0
$started = @()

function Listen($name) {
    $script:started += Start-Process "$work\$name.exe" "listen $work\$name.txt 120000" -PassThru -NoNewWindow
}
function MicMute($argument) {
    # Not -Wait: that would also wait for the background process it starts.
    $process = Start-Process $MicMute $argument -PassThru
    $null = $process.Handle # Keeps the exit code readable.
    if (-not $process.WaitForExit(15000)) { throw "MicMute $argument did not finish" }
    if ($process.ExitCode) { throw "MicMute $argument failed" }
    Start-Sleep -Milliseconds 900
}
function Expect($moment, $levels) {
    foreach ($name in $levels.Keys) {
        $level = [double](Get-Content "$work\$name.txt")
        $ok = ($level -gt 0.01) -eq $levels[$name]
        if (-not $ok) { $script:failed++ }
        '{0} {1}: {2} level={3}' -f $(if ($ok) { 'ok  ' } else { 'FAIL' }), $moment, $name, $level
    }
}
function Hold($moment, $levels) {
    $key = Start-Process "$work\tone.exe" 'key 2500' -PassThru -NoNewWindow
    Start-Sleep -Milliseconds 950
    $before = $script:failed
    Expect $moment $levels
    if ($script:failed -ne $before) {
        $null = Start-Process $MicMute '--diagnose' -RedirectStandardOutput "$work\diagnose.txt" -PassThru -Wait
        Get-Content "$work\diagnose.txt"
    }
    $key.WaitForExit()
    Start-Sleep -Milliseconds 800
}

try {
    @{ shortcut = @('KEY_F24'); sound_enabled = $false } | ConvertTo-Json |
        Set-Content $env:MICMUTE_SETTINGS_FILE -Encoding utf8NoBOM
    $started += Start-Process "$work\tone.exe" 'tone 120000' -PassThru -NoNewWindow
    Listen 'first'; Listen 'second'
    Start-Sleep 3
    Expect 'before MicMute' @{ first = $true; second = $true }
    MicMute '--start'
    Expect 'started' @{ first = $false; second = $false }
    Hold 'shortcut held' @{ first = $true; second = $true }
    Expect 'shortcut released' @{ first = $false; second = $false }
    Listen 'late'
    Start-Sleep 2
    Expect 'app started later' @{ late = $false }

    MicMute '--quit'
    Expect 'quit' @{ first = $true; second = $true; late = $true }

    MicMute '--start'
    Expect 'started again' @{ first = $false; second = $false; late = $false }
    Hold 'shortcut held again' @{ first = $true; second = $true; late = $true }
    Expect 'shortcut released' @{ first = $false; second = $false; late = $false }

    # A crash leaves the microphone muted; the next run must know that it was open.
    Get-Process MicMute | Stop-Process -Force
    Start-Sleep 1
    Expect 'after a crash' @{ first = $false }
    MicMute '--start'
    MicMute '--stop'
    Expect 'stopped' @{ first = $true; second = $true; late = $true }
} finally {
    Get-Process MicMute -ErrorAction SilentlyContinue | Stop-Process -Force
    $started | Stop-Process -Force -ErrorAction SilentlyContinue
}
if ($script:failed) { throw "$($script:failed) checks failed" }
'All audio checks passed'
