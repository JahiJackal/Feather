#!/usr/bin/env bash
# Push the latest VMShare/Feather.exe into the installed Feather folder inside
# the libvirt Windows VM via QEMU Guest Agent (no SSH or guest networking needed).
set -euo pipefail

VM_NAME="${FEATHER_VM_NAME:-win11-ltsc}"
LIBVIRT_URI="${FEATHER_LIBVIRT_URI:-qemu:///system}"

if ! command -v virsh >/dev/null 2>&1; then
    echo "virsh not installed; skipping VM sync." >&2
    exit 1
fi

if ! virsh -c "$LIBVIRT_URI" qemu-agent-command "$VM_NAME" '{"execute":"guest-ping"}' >/dev/null 2>&1; then
    echo "QEMU guest agent on '$VM_NAME' is not reachable (VM off or guest agent not installed/started)." >&2
    exit 1
fi

PS_SCRIPT='
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# 1. Locate the VirtIOFS share (volume label "vmshare" or drive containing Feather.exe)
$shareDir = $null
foreach ($d in [IO.DriveInfo]::GetDrives()) {
    if (-not $d.IsReady) { continue }
    $cand = Join-Path $d.RootDirectory.FullName "Feather.exe"
    if ($d.VolumeLabel -eq "vmshare" -and (Test-Path $cand)) {
        $shareDir = $d.RootDirectory.FullName
        break
    }
}
if (-not $shareDir) {
    foreach ($d in [IO.DriveInfo]::GetDrives()) {
        if (-not $d.IsReady) { continue }
        $cand = Join-Path $d.RootDirectory.FullName "Feather.exe"
        if ((Test-Path $cand) -and ($d.DriveType -eq "Network" -or $d.DriveFormat -like "*virtio*" -or $d.RootDirectory.FullName -ne "C:\")) {
            $shareDir = $d.RootDirectory.FullName
            break
        }
    }
}
if (-not $shareDir) {
    throw "Could not find Feather.exe on the VMShare drive."
}

# 2. Find all installed Feather locations across loaded user registry hives (qemu-ga runs as SYSTEM)
$targets = New-Object System.Collections.Generic.HashSet[string] ([StringComparer]::OrdinalIgnoreCase)
foreach ($sidKey in Get-ChildItem Registry::HKEY_USERS -ErrorAction SilentlyContinue) {
    $regPath = Join-Path $sidKey.PSPath "Software\Microsoft\Windows\CurrentVersion\Uninstall\Feather"
    if (Test-Path $regPath) {
        $loc = (Get-ItemProperty -Path $regPath -Name InstallLocation -ErrorAction SilentlyContinue).InstallLocation
        if ($loc -and (Test-Path $loc)) {
            [void]$targets.Add($loc)
        }
    }
}
# Fallback: standard per-user location if registry key was not loaded
foreach ($profile in Get-ChildItem "C:\Users" -Directory -ErrorAction SilentlyContinue) {
    $fallback = Join-Path $profile.FullName "AppData\Local\Programs\Feather"
    if (Test-Path (Join-Path $fallback "Feather.exe")) {
        [void]$targets.Add($fallback)
    }
}
if ($targets.Count -eq 0) {
    throw "No installed Feather folder found in the VM."
}

# 3. Stop running Feather processes so Feather.exe is unlocked
$running = Get-Process -Name "Feather" -ErrorAction SilentlyContinue
if ($running) {
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 500
}

# 4. Copy Feather.exe (and FFmpeg helper/license if present) into each install location
$files = @("Feather.exe", "feather-ffmpeg.exe", "feather-ffmpeg-LICENSE.txt")
foreach ($destDir in $targets) {
    foreach ($name in $files) {
        $src = Join-Path $shareDir $name
        if (Test-Path $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $destDir $name) -Force
        }
    }
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $destDir "Feather.exe")).Hash.Substring(0, 12)
    Write-Output "Synced $destDir\Feather.exe (sha256: $hash)"
}
'

python3 - "$LIBVIRT_URI" "$VM_NAME" "$PS_SCRIPT" <<'PY'
import base64
import json
import subprocess
import sys
import time

uri, vm, script = sys.argv[1], sys.argv[2], sys.argv[3]
encoded = base64.b64encode(script.encode("utf-16-le")).decode("ascii")

exec_cmd = {
    "execute": "guest-exec",
    "arguments": {
        "path": r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        "arg": ["-NoProfile", "-NonInteractive", "-EncodedCommand", encoded],
        "capture-output": True,
    },
}

def qga(payload):
    out = subprocess.check_output(
        ["virsh", "-c", uri, "qemu-agent-command", vm, json.dumps(payload)],
        text=True,
    )
    return json.loads(out)["return"]

pid = qga(exec_cmd)["pid"]

for _ in range(60):
    status = qga({"execute": "guest-exec-status", "arguments": {"pid": pid}})
    if status.get("exited"):
        stdout = base64.b64decode(status.get("out-data", "")).decode("utf-8", "replace").strip()
        stderr = base64.b64decode(status.get("err-data", "")).decode("utf-8", "replace").strip()
        if stdout:
            print(stdout)
        if stderr:
            print(stderr, file=sys.stderr)
        sys.exit(status.get("exitcode", 1))
    time.sleep(0.25)

print("Timed out waiting for guest-exec to finish.", file=sys.stderr)
sys.exit(1)
PY
