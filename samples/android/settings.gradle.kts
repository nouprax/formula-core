// The sample: a Markdown-like host over the library (host), its tests
// (geometry and pixels, on the JVM with Robolectric and on a device), and
// an app showing samples/document.md (app). The library's modules are
// part of this build. Build the native parts first:
// ../../platforms/android/build.sh.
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
    versionCatalogs {
        create("libs") {
            from(files("../../platforms/android/gradle/libs.versions.toml"))
        }
    }
}

rootProject.name = "sample"
include(":formula", ":compose", ":host", ":app")
project(":formula").projectDir = file("../../platforms/android/formula")
project(":compose").projectDir = file("../../platforms/android/compose")
