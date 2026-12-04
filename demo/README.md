# Demo app

A chat app on the [pVM library](../docs/android-library.md): load the model
into a protected VM, then ask it questions. It holds only UI code.

To build and run it, follow the [startup guide](../docs/startup-guide.md).

The prompt uses Qwen3's chat template with thinking turned off, and Qwen3's
recommended sampling, both in `MainActivity.kt`. Change them to match your
model.