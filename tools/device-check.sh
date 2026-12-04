#!/usr/bin/env bash
# Checks over adb that the connected phone can run the pVM app, and says how to fix what is missing.
#
#   tools/device-check.sh [PACKAGE]      PACKAGE defaults to io.github.enclaveml.pvmapp
#
# Set ANDROID_SERIAL to choose a device when several are connected.
set -uo pipefail

package="${1:-io.github.enclaveml.pvmapp}"
permission="android.permission.MANAGE_VIRTUAL_MACHINE"
failed=0

ok() { echo "  ok    $1"; }
fail() { echo "  FAIL  $1"; echo "        $2"; failed=1; }
prop() { adb shell getprop "$1" 2>/dev/null | tr -d '\r'; }

command -v adb >/dev/null || { echo "adb is not installed (Android SDK platform-tools)"; exit 1; }
if [[ "$(adb get-state 2>/dev/null)" != "device" ]]; then
    echo "No device: connect one with USB debugging on, or set ANDROID_SERIAL."
    exit 1
fi
echo "$(prop ro.product.model), Android $(prop ro.build.version.release)"

sdk="$(prop ro.build.version.sdk)"
if [[ "$sdk" -ge 35 ]]; then
    ok "API level $sdk"
else
    fail "API level $sdk" "VM attestation needs Android 15 (API 35) or later."
fi

# Android reads this boolean property as true for "true" or "1"; Pixels print "1".
pvm="$(prop ro.boot.hypervisor.protected_vm.supported)"
if [[ "$pvm" == "true" || "$pvm" == "1" ]]; then
    ok "protected VMs supported"
else
    fail "protected VMs not supported" "This device's firmware has no pKVM protected VMs. See docs/device-setup.md."
fi

if adb shell pm path "$package" 2>/dev/null | grep -q '^package:'; then
    ok "$package installed"
    if adb shell dumpsys package "$package" 2>/dev/null | grep -q "$permission: granted=true"; then
        ok "$permission granted"
    else
        fail "$permission not granted" "adb shell pm grant $package $permission"
    fi
else
    fail "$package not installed" "Build it (docs/building.md) and adb install the APK."
fi

# Information only: the app may reach the server over the network instead.
if adb reverse --list 2>/dev/null | grep -q 'tcp:8443'; then
    ok "adb reverse forwards port 8443 to this computer"
else
    echo "  info  no adb reverse for port 8443; fine if the app reaches the server over the network"
fi

exit "$failed"
