# Device setup

With the phone connected and the app installed, run:

```bash
tools/device-check.sh
```

It checks the phone and the app, and prints the command that fixes each
problem. For another app, add its package name.

## The phone

You need a phone that supports protected VMs, on Android 15 or later, for
example a recent Pixel. This must print `1` or `true`:

```bash
adb shell getprop ro.boot.hypervisor.protected_vm.supported
```

## The permission

An app cannot ask the user for permission to create VMs. Grant it over adb
after each install:

```bash
adb shell pm grant io.github.enclaveml.pvmapp android.permission.MANAGE_VIRTUAL_MACHINE
```

## Reaching the server

By default everything is set up for USB: the certificate, the app and the
server all use `127.0.0.1`. Forward the port to the phone:

```bash
adb reverse tcp:8443 tcp:8443
```

For a server on the local network, use its address in three places:
`SERVER_IP=<address> ./ca/generate.sh`, the app built with
`-PserverUrl=https://<address>:8443`, and the server started with
`SERVER_IP=<address>`.

## Logs

```bash
adb logcat -s PrivateModel pvm-payload
```

The VM's own log appears only for a debuggable VM, which the server rejects by
default; see [policy](policy.md#debug-the-vm).
