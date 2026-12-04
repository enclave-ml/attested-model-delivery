// The demo app, built with the pVM library in ../android.
pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}

rootProject.name = "demo"

include(":app")
include(":pvm")
project(":pvm").projectDir = file("../android")
