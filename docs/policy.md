# Approving app builds

The server gives the model only to app builds listed in
[`server/config/policy.json`](../server/config/policy.json). Each build has
different code, so approve every build you install. From the repository root:

```bash
PYTHONPATH=server/avf-attestation python3 -m avf_attestation add-build server/config/policy.json demo/app/build/outputs/apk/debug/app-debug.apk --replace
```

Then restart the server. `--replace` drops older builds of the same app. The
policy starts empty, so the server does not start until a build is approved.

## Use one signing key

A build is also identified by its signing key, and each computer has its own
debug key. Sign every build you approve with the same key; see
[building](building.md#use-your-own-signing-key).

## Debug the VM

An app built with `-PvmDebug=true` runs a debuggable VM, whose log you can
read. Its memory is readable too, so the server rejects it. To accept it while
you develop, set `"require_secure_vm": false` in the policy. Never do this with
a real model.

More, including what each policy field means, in avf-attestation's
[approving a build](https://github.com/enclave-ml/avf-attestation/blob/main/docs/approving-a-build.md).
