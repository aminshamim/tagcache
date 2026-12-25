// swift-tools-version: 5.9
import PackageDescription

// Client for TagCache 1.0.8 (MIT). SwiftPM takes the package version from the git tag.
let package = Package(
    name: "TagCache",
    platforms: [.macOS(.v12), .iOS(.v15), .tvOS(.v15), .watchOS(.v8)],
    products: [.library(name: "TagCache", targets: ["TagCache"])],
    targets: [
        .target(name: "TagCache"),
        .executableTarget(name: "Quickstart", dependencies: ["TagCache"], path: "Examples/Quickstart"),
        .testTarget(name: "TagCacheTests", dependencies: ["TagCache"]),
    ]
)
