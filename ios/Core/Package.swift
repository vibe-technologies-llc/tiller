// swift-tools-version: 6.2

import PackageDescription

let built = Context.packageDirectory + "/Built"

let package = Package(
    name: "Core",
    platforms: [.iOS(.v17)],
    products: [
        .library(name: "TillerPhone", targets: ["TillerPhone", "TillerMobile"])
    ],
    targets: [
        .target(
            name: "TillerMobileFFI",
            path: "Built/TillerMobileFFI",
            linkerSettings: [
                .linkedLibrary("tiller_mobile"),
                .unsafeFlags(["-L\(built)/ios"], .when(platforms: [.iOS])),
                .unsafeFlags(["-L\(built)/linux"], .when(platforms: [.linux])),
            ]
        ),
        .target(name: "TillerMobile", dependencies: ["TillerMobileFFI"], path: "Built/TillerMobile"),
        .target(
            name: "TillerPhone",
            dependencies: ["TillerMobile"],
            swiftSettings: [.unsafeFlags(["-warnings-as-errors"])]
        ),
        .testTarget(
            name: "TillerPhoneTests",
            dependencies: ["TillerPhone", "TillerMobile"],
            swiftSettings: [.unsafeFlags(["-warnings-as-errors"])]
        ),
    ]
)
