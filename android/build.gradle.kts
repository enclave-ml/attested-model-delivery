// The pVM Android library: PrivateModel and the payload (libpayload.so) it runs in the VM.
plugins {
    id("com.android.library")
}

android {
    namespace = "io.github.enclaveml.pvm"
    compileSdk = 35
    ndkVersion = "27.2.12479018"

    defaultConfig {
        // AVF remote attestation (AVmPayload_requestAttestation) needs API 35.
        minSdk = 35
        // Protected VMs are arm64 only.
        ndk { abiFilters += "arm64-v8a" }
        // Always optimise the payload: a debug llama.cpp is far too slow to use.
        externalNativeBuild { cmake { arguments += "-DCMAKE_BUILD_TYPE=Release" } }
    }
    externalNativeBuild {
        cmake {
            path = file("../vm/CMakeLists.txt")
            version = "3.22.1"
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

dependencies {
    // android.system.virtualmachine is a system API, missing from the public SDK.
    compileOnly(files("libs/framework-virtualization-stubs.jar"))
    implementation("com.fasterxml.jackson.dataformat:jackson-dataformat-cbor:2.17.2")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    testImplementation("junit:junit:4.13.2")
}
