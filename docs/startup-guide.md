# Startup guide

Run the demo app on a phone, with the delivery server on your computer. Run
every command from the repository root.

## What you need

- Docker and Python 3.10 or later.
- `adb`, and a phone with protected VMs connected over USB
  ([device setup](device-setup.md)).
- A model in GGUF format, under 768 MiB. The demo's chat template is for
  Qwen3, for example `Qwen3-0.6B-Q8_0.gguf` from Hugging Face's
  `Qwen/Qwen3-0.6B-GGUF`.
- Google's AVF root certificate, saved as `google_root_ca.pem`.

## Set up once

Get the code:

```bash
git clone --recurse-submodules https://github.com/enclave-ml/attested-model-delivery
cd attested-model-delivery
```

Build the image that builds the Android apps. This takes a while:

```bash
docker build --platform linux/amd64 -t android-builder builder
```

Install what the attestation tool needs:

```bash
pip install -r server/avf-attestation/requirements.txt
```

## Run the demo

1. Create test keys, and add the AVF root:

   ```bash
   ./ca/generate.sh
   cp /path/to/google_root_ca.pem ca/out/
   ```

2. Build the app:

   ```bash
   (cd demo && ../builder/build.sh ./gradlew :app:assembleDebug)
   ```

3. Install it, allow it to create VMs, and check the phone:

   ```bash
   adb install demo/app/build/outputs/apk/debug/app-debug.apk
   adb shell pm grant io.github.enclaveml.pvmapp android.permission.MANAGE_VIRTUAL_MACHINE
   tools/device-check.sh
   ```

4. Tell the server to trust this build:

   ```bash
   PYTHONPATH=server/avf-attestation python3 -m avf_attestation add-build server/config/policy.json demo/app/build/outputs/apk/debug/app-debug.apk --replace
   ```

5. Put the model in `models/`, then start the server and let the phone reach
   it over USB. The first start encrypts the model:

   ```bash
   MODEL_FILE=models/Qwen3-0.6B-Q8_0.gguf MODEL_ID=qwen3-0.6b docker compose -f server/compose.yaml up --build -d
   adb reverse tcp:8443 tcp:8443
   ```

6. On the phone, open **Private model** and tap **Start**. The Log tab shows
   the delivery; then ask something in the Chat tab.

   <img src="images/app-delivery.png" width="300" alt="The app's log: the VM is attested, and the model downloaded and stored">

7. Tap **Stop**, then **Start** again. The VM loads the model it stored,
   without the server; you can stop the server first to check.

   <img src="images/app-restore.png" width="300" alt="The app's log after a restart: the VM loads its stored model">

To stop the server:

```bash
docker compose -f server/compose.yaml down
```

To serve another model, stop the server, delete the old package, and start it
with a new version:

```bash
rm -rf model-package
MODEL_FILE=models/new.gguf MODEL_ID=my-model MODEL_VERSION=2 docker compose -f server/compose.yaml up -d
```

Then tap ⋮ → **Update model** on the phone. The app fetches a model only when
its ID or version changes, and the server will not start while
`model-package/` holds a different model or version.

## If something fails

- **The server rejects the phone.** Add `DEBUG_ERRORS=1` before the
  `docker compose` command to see which check failed. Every rebuilt app needs
  step 4 again.
- **The app says `Failed to create idsig`.** The APK needs a v3 signature:
  build it with `enableV3Signing = true`, as the demo does.
- **`build.sh` says there is no image.** Build it as in [Set up once](#set-up-once).
- **`server/avf-attestation` is empty.** Run `git submodule update --init`.

## More

- [Tests](testing.md)
- [Building](building.md), [approving builds](policy.md)
- [Using the library in your app](android-library.md)