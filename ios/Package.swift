// swift-tools-version: 6.2

import PackageDescription

let sdk = Context.environment["TILLER_IOS_SDK"].map { ["-Xclang-linker", "-isysroot", "-Xclang-linker", $0] } ?? []

let package = Package(
    name: "Tiller",
    platforms: [.iOS(.v17)],
    products: [
        .library(name: "Tiller", targets: ["Tiller"])
    ],
    dependencies: [
        .package(path: "Core")
    ],
    targets: [
        .target(
            name: "Tiller",
            dependencies: [.product(name: "TillerPhone", package: "Core")],
            swiftSettings: [
                .unsafeFlags(["-warnings-as-errors"]),
                .unsafeFlags(["-Xfrontend", "-disable-autolink-framework", "-Xfrontend", "SwiftUICore"]),
            ],
            linkerSettings: [.unsafeFlags(["-Xlinker", "-S", "-Xlinker", "-x"] + sdk)]
        )
    ]
)
