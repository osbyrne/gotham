// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "GothamApp",
    platforms: [
        .macOS(.v26)
    ],
    products: [
        .executable(name: "gotham-macos", targets: ["GothamApp"])
    ],
    targets: [
        .executableTarget(
            name: "GothamApp",
            path: "Sources/GothamApp",
            linkerSettings: [
                .linkedFramework("AppKit"),
                .linkedFramework("ApplicationServices"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("ServiceManagement")
            ]
        ),
        .testTarget(
            name: "GothamAppTests",
            dependencies: ["GothamApp"],
            path: "Tests/GothamAppTests"
        )
    ]
)
