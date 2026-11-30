plugins {
    alias(libs.plugins.library) apply false
    alias(libs.plugins.application) apply false
    alias(libs.plugins.kotlin) apply false
    alias(libs.plugins.compose) apply false
}

// samples/document.md, which every sample renders, as an asset.
val document by tasks.registering(Copy::class) {
    from("../document.md")
    into(layout.buildDirectory.dir("document"))
}
