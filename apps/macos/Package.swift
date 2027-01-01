// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "PaneSetMac",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .library(
            name: "PaneSetMacCore",
            targets: ["PaneSetMacCore"]
        ),
        .executable(
            name: "PaneSet",
            targets: ["PaneSetMacApp"]
        ),
    ],
    targets: [
        .target(
            name: "PaneSetMacCore",
            path: "Sources/PaneSetMacCore"
        ),
        .executableTarget(
            name: "PaneSetMacApp",
            dependencies: ["PaneSetMacCore"],
            path: "Sources/PaneSetMacApp",
            linkerSettings: [
                .linkedFramework("AppKit"),
                .linkedFramework("Carbon"),
                .linkedFramework("ScreenCaptureKit"),
            ]
        ),
        .testTarget(
            name: "PaneSetMacTests",
            dependencies: ["PaneSetMacCore"],
            path: "Tests/PaneSetMacTests"
        ),
    ]
)
