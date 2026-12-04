// Demo chat app: a model delivered to, and run in, a protected VM through the pvm library.
plugins {
    id("com.android.application")
}

// Copies the keys from ca/generate.sh into the APK's assets: the owner's public key, which the
// payload reads, and the CA that signs the server's TLS certificate, which the app pins.
abstract class CopyKeys : DefaultTask() {
    @get:InputFiles abstract val ownerKey: ConfigurableFileCollection
    @get:InputFiles abstract val serverCa: ConfigurableFileCollection
    @get:OutputDirectory abstract val output: DirectoryProperty

    @TaskAction
    fun copy() {
        mapOf("owner.pub" to ownerKey.singleFile, "server_ca.crt" to serverCa.singleFile).forEach { (name, file) ->
            check(file.isFile) { "$file is missing: run ca/generate.sh, or set -PownerKeyFile and -PserverCaFile" }
            file.copyTo(output.file(name).get().asFile, overwrite = true)
        }
    }
}

val copyKeys = tasks.register<CopyKeys>("copyKeys") {
    ownerKey.from(findProperty("ownerKeyFile") ?: "../../ca/out/model_signing.pub")
    serverCa.from(findProperty("serverCaFile") ?: "../../ca/out/ca.crt")
}

androidComponents {
    onVariants { variant -> variant.sources.assets?.addGeneratedSourceDirectory(copyKeys, CopyKeys::output) }
}

android {
    namespace = "io.github.enclaveml.pvmapp"
    compileSdk = 35
    // This module compiles no native code, but packaging strips debug symbols from the
    // libraries' .so files with this NDK. Without it, Gradle looks for another NDK version,
    // cannot strip them, and the APK is several times larger.
    ndkVersion = "27.2.12479018"

    defaultConfig {
        applicationId = "io.github.enclaveml.pvmapp"
        minSdk = 35
        targetSdk = 35
        versionCode = 1
        versionName = "0.1"
        ndk { abiFilters += "arm64-v8a" }
        // The default reaches the server on your computer over USB, with adb reverse.
        val serverUrl = findProperty("serverUrl") ?: "https://127.0.0.1:8443"
        buildConfigField("String", "SERVER_URL", "\"$serverUrl\"")
        // A debuggable VM shows its output in the app, but the default server policy rejects it.
        buildConfigField("boolean", "VM_DEBUG", "${findProperty("vmDebug") == "true"}")
    }
    buildFeatures { buildConfig = true }
    packaging {
        // Microdroid loads libpayload.so from the APK, so native libraries stay uncompressed.
        jniLibs { useLegacyPackaging = true }
    }
    signingConfigs {
        getByName("debug") {
            // AVF reads the v3 signature to start the VM ("Failed to create idsig" without it).
            enableV3Signing = true
            // The v4 signature carries the code hash the server approves.
            enableV4Signing = true
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(project(":pvm"))
}
