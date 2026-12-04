# Android library

`PrivateModel` runs a model inside an Android protected VM. The server delivers
the model only after the VM proves what it runs. The library's Gradle build
also builds the payload in [`vm/`](../vm), and ships it in your app.

- [Using the library](../docs/android-library.md)
- [Messages between the app and the VM](../docs/vm-messages.md)
- [Tests](../docs/testing.md)
