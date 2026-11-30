// The Android library: formula (TextView spans, Canvas) and compose
// (Jetpack Compose). Build the native parts first: ./build.sh. The sample,
// samples/android, includes these two modules in its own build.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "formula-core-android"
include(":formula", ":compose")
