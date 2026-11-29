// swift-tools-version:5.9
// FormulaCore for iOS and macOS (platforms/apple). At the repository root,
// so that the repository can be a package dependency. Build
// FormulaCoreFFI.xcframework and the generated bindings first:
// platforms/apple/build.sh (on macOS).
import PackageDescription

let package = Package(
    name: "FormulaCore",
    platforms: [.iOS(.v16), .macOS(.v14)],
    products: [
        .library(name: "FormulaCore", targets: ["FormulaCore"])
    ],
    targets: [
        // The Rust library (static, per platform) and its C header.
        .binaryTarget(name: "FormulaCoreFFI", path: "platforms/apple/FormulaCoreFFI.xcframework"),
        // UniFFI's generated Swift over it; FormulaCore wraps it.
        .target(
            name: "FormulaCoreBindings", dependencies: ["FormulaCoreFFI"],
            path: "platforms/apple/Sources/FormulaCoreBindings"),
        .target(
            name: "FormulaCore", dependencies: ["FormulaCoreBindings"],
            path: "platforms/apple/Sources/FormulaCore"),
        .testTarget(
            name: "FormulaCoreTests", dependencies: ["FormulaCore"],
            path: "platforms/apple/Tests/FormulaCoreTests"),
    ]
)
