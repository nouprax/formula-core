// swift-tools-version:5.9
// The sample: a Markdown-like host over FormulaCore, a macOS app showing
// samples/document.md, and the tests (geometry and pixels). Build the
// package first: ../../platforms/apple/build.sh.
import PackageDescription

let package = Package(
    name: "Sample",
    platforms: [.iOS(.v16), .macOS(.v14)],
    dependencies: [.package(path: "../../platforms/apple")],
    targets: [
        .target(name: "Host", dependencies: [.product(name: "FormulaCore", package: "apple")]),
        .executableTarget(name: "Sample", dependencies: ["Host"]),
        // Goldens are read from (and with FORMULA_CORE_UPDATE_SNAPSHOTS=1
        // written to) Tests/HostTests/golden in the source tree.
        .testTarget(name: "HostTests", dependencies: ["Host"], exclude: ["golden"]),
    ]
)
