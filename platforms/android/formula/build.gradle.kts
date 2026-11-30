// The library: formula-core's Kotlin API over the UniFFI bindings, with
// spans for TextView / StaticLayout and drawing on android.graphics.Canvas.
// ./build.sh puts the bindings and the native libraries in native/.
plugins {
    alias(libs.plugins.library)
    alias(libs.plugins.kotlin)
}

android {
    namespace = "formula.core"
    compileSdk = 35

    defaultConfig {
        minSdk = 26
        consumerProguardFiles("consumer-rules.pro")
    }

    sourceSets["main"].java.srcDir("native/kotlin")
    sourceSets["main"].jniLibs.srcDir("native/jni")

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all {
                // The JVM tests load the host's build of the Rust library.
                it.systemProperty("jna.library.path", file("native/host").absolutePath)
                it.systemProperty("robolectric.graphicsMode", "NATIVE")
                it.testLogging {
                    events("failed")
                    exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
                }
            }
        }
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    // The bindings call the Rust library through JNA.
    implementation(libs.jna) { artifact { type = "aar" } }
    testImplementation(libs.jna)
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
}
