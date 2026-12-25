#!/usr/bin/env bash
set -euo pipefail

readonly OLDEST_IOS=17.0
readonly IDENTIFIER=${TILLER_BUNDLE_ID:-tiller.phone}
readonly PHONE=aarch64-apple-ios
readonly CARGO_FOLDER=${CARGO_HOME:-$HOME/.cargo}

ios=$(cd -- "$(dirname -- "$0")" && pwd)
workspace=$(dirname -- "$ios")
built=$ios/Core/Built
target=${CARGO_TARGET_DIR:-$workspace/target}

say() {
    printf '%s\n' "$1" >&2
}

need() {
    command -v "$1" >/dev/null || {
        say "$1 is not on the PATH. $2"
        exit 1
    }
}

on_a_mac() {
    [[ $OSTYPE == darwin* ]]
}

phone_sdk() {
    if on_a_mac; then
        xcrun --sdk iphoneos --show-sdk-path
    else
        printf '%s\n' "$HOME/.swiftpm/swift-sdks/darwin.artifactbundle/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk"
    fi
}

checksum_of() {
    if on_a_mac; then
        shasum -a 256 <"$1"
    else
        sha256sum <"$1"
    fi | cut -c1-64
}

toolchain() {
    swiftc -print-target-info | sed -n 's|.*"runtimeResourcePath" *: *"\(.*\)/lib/swift".*|\1/bin|p'
}

write_the_bindings() {
    local library=$1

    mkdir -p "$built/bindings" "$built/TillerMobile" "$built/TillerMobileFFI/include"

    cargo run --quiet --package tiller-bindgen --features cli -- \
        generate --language swift --no-format --out-dir "$built/bindings" "$library"

    cp "$built/bindings/tiller_mobile.swift" "$built/TillerMobile/"
    cp "$built/bindings/tiller_mobileFFI.h" "$built/TillerMobileFFI/include/"

    printf 'module tiller_mobileFFI {\n    header "tiller_mobileFFI.h"\n    export *\n}\n' \
        >"$built/TillerMobileFFI/include/module.modulemap"
    printf 'const char tiller_mobile_is_linked_anew_for[] = "%s";\n' "$(checksum_of "$library")" \
        >"$built/TillerMobileFFI/library.c"
}

bring_in() {
    local library=$1 platform=$2

    mkdir -p "$built/$platform"
    cp "$library" "$built/$platform/"
    write_the_bindings "$library"
}

build_the_library_for_the_phone() {
    local sdk=$1 tools nameless
    local -a cross

    tools=$(toolchain)
    nameless="--remap-path-prefix=$CARGO_FOLDER=cargo"$'\x1f'"--remap-path-prefix=$workspace=tiller"

    cross=(CARGO_ENCODED_RUSTFLAGS="$nameless" IPHONEOS_DEPLOYMENT_TARGET="$OLDEST_IOS")

    if ! on_a_mac; then
        cross+=(
            SDKROOT="$sdk"
            CC_aarch64_apple_ios="$tools/clang"
            AR_aarch64_apple_ios="$tools/llvm-ar"
            CFLAGS_aarch64_apple_ios="--target=arm64-apple-ios$OLDEST_IOS -isysroot $sdk"
        )
    fi

    env "${cross[@]}" \
        cargo rustc --package tiller-mobile --lib --crate-type staticlib --profile mobile --target "$PHONE"

    bring_in "$target/$PHONE/mobile/libtiller_mobile.a" ios
}

build_the_app() {
    local sdk

    need swiftc "It comes with Swift 6.4 from swift.org."
    need xtool "It is at https://github.com/xtool-org/xtool."
    need zip "Every distribution has a package of that name."

    sdk=$(phone_sdk)

    [[ -d $sdk ]] || {
        say "The iOS SDK is not installed. On Linux 'xtool sdk install Xcode.xip' does that, on a Mac Xcode brings it."
        exit 1
    }

    build_the_library_for_the_phone "$sdk"
    write_the_description

    (cd "$ios" && TILLER_IOS_SDK="$sdk" xtool dev build --configuration release)

    forget_this_computer "$ios/xtool/Tiller.app/Tiller"
    refuse_what_the_oldest_ios_lacks "$ios/xtool/Tiller.app/Tiller"
    pack "$ios/xtool/Tiller.app" "$workspace/dist/tiller.ipa"
    say "the app is in dist/tiller.ipa, unsigned, as $IDENTIFIER"
}

forget_this_computer() {
    local program=$1 tools path

    tools=$(toolchain)

    "$tools/llvm-objdump" --macho --private-headers "$program" |
        sed -n "s|^ *path \($HOME/.*\) (offset [0-9]*)\$|\1|p" |
        while read -r path; do
            forget_a_path "$path" "$program"
        done

    if grep --quiet --fixed-strings --text "$HOME/" "$program"; then
        say "The app still names folders of this computer."
        exit 1
    fi
}

forget_a_path() {
    local path=$1 program=$2

    if on_a_mac; then
        xcrun install_name_tool -delete_rpath "$path" "$program"
    else
        (exec -a llvm-install-name-tool "$(toolchain)/llvm-objcopy" -delete_rpath "$path" "$program")
    fi
}

refuse_what_the_oldest_ios_lacks() {
    local tools

    tools=$(toolchain)

    if "$tools/llvm-nm" --undefined-only "$1" | grep swift_task_deinitOnExecutor >/dev/null; then
        say "The app has an isolated deinit, which iOS $OLDEST_IOS does not know."
        exit 1
    fi

    if "$tools/llvm-objdump" --macho --dylibs-used "$1" | grep SwiftUICore >/dev/null; then
        say "The app asks for SwiftUICore, which iOS $OLDEST_IOS does not have, and would not start there."
        exit 1
    fi
}

pack() {
    local app=$1 ipa=$2 payload

    payload=$(dirname -- "$app")/Payload

    rm -rf "$payload" "$ipa"
    mkdir -p "$payload" "$(dirname -- "$ipa")"
    mv "$app" "$payload/"
    (cd "$(dirname -- "$payload")" && zip --quiet --recurse-paths -X "$ipa" Payload)
}

write_the_description() {
    {
        printf 'version: 1\nbundleID: %s\nproduct: Tiller\ninfoPath: Info.plist\n' "$IDENTIFIER"
        printf 'iconPath: ../crates/tiller-web/icons/apple-touch-icon.png\nresources:\n'
        printf '  - ../assets/fonts/%s\n' \
            Inter-Regular.ttf Inter-SemiBold.ttf Inter-LICENSE.txt \
            JetBrainsMono-Regular.ttf JetBrainsMono-Bold.ttf JetBrainsMono-LICENSE.txt
    } >"$ios/xtool.yml"
}

test_on_this_computer() {
    need swift "It comes with Swift 6.4 from swift.org."

    cargo build --package tiller-server --package tiller-sim
    cargo rustc --package tiller-mobile --lib --crate-type staticlib
    bring_in "$target/debug/libtiller_mobile.a" linux

    cd "$ios/Core"
    TILLER_PROGRAMS="$target/debug" swift test "$@"
}

cd "$workspace"

case ${1:-app} in
app) build_the_app ;;
test) test_on_this_computer "${@:2}" ;;
*)
    say "usage: ios/build.sh [app | test [swift test's own options]]"
    exit 2
    ;;
esac
