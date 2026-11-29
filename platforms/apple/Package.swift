// swift-tools-version:5.9
// FormulaCore for iOS and macOS. Build FormulaCoreFFI.xcframework and the
// generated bindings first: ./build.sh (on macOS).
import PackageDescription

let package = Package(
    name: "FormulaCore",
    platforms: [.iOS(.v16), .macOS(.v14)],
    products: [
        .library(name: "FormulaCore", targets: ["FormulaCore"])
    ],
    targets: [
        // The Rust library (static, per platform) and its C header.
        .binaryTarget(name: "FormulaCoreFFI", path: "FormulaCoreFFI.xcframework"),
        // UniFFI's generated Swift over it; FormulaCore wraps it.
        .target(name: "FormulaCoreBindings", dependencies: ["FormulaCoreFFI"]),
        .target(name: "FormulaCore", dependencies: ["FormulaCoreBindings"]),
        .testTarget(name: "FormulaCoreTests", dependencies: ["FormulaCore"]),
    ]
)
