// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "KeyloomCore",
    platforms: [
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        .library(
            name: "KeyloomFFI",
            targets: ["KeyloomFFI"]
        ),
        .library(
            name: "KeyloomAppKit",
            targets: ["KeyloomAppKit"]
        ),
    ],
    targets: [
        .binaryTarget(
            name: "KeyloomFFIBinary",
            path: "Frameworks/KeyloomFFI.xcframework"
        ),
        .target(
            name: "KeyloomFFI",
            dependencies: ["KeyloomFFIBinary"],
            path: "Sources/KeyloomFFI",
            swiftSettings: [
                .swiftLanguageMode(.v5),
            ]
        ),
        .target(
            name: "KeyloomAppKit",
            dependencies: ["KeyloomFFI"],
            path: "Sources/KeyloomAppKit"
        ),
        .testTarget(
            name: "KeyloomAppKitTests",
            dependencies: ["KeyloomAppKit"],
            path: "Tests/KeyloomAppKitTests"
        ),
    ]
)
