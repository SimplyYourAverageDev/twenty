// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "TwentyNative",
    platforms: [.macOS(.v13)],
    products: [
        .library(name: "TwentyNative", type: .static, targets: ["TwentyNative"])
    ],
    targets: [
        .target(name: "TwentyNative", path: "Sources/TwentyNative")
    ]
)
