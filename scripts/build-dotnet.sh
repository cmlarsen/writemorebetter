#!/usr/bin/env bash
#
# Builds the .NET binding of writemorebetter: the C# sources uniffi-bindgen-cs generates from the
# writemorebetter-swift cdylib (the same library the XCFramework wraps), the native library for
# one runtime identifier at a time, and the release archives.
#
# The generated C# in dotnet/WriteMoreBetter/Generated/ is committed and never hand-edited;
# `bindings` regenerates it. The two English data binaries (en_tokenizer.bin, en_rules.bin) are
# LGPL-2.1 resources and are not part of the binding: the checker loads them from disk at
# runtime, as with the Swift package.
#
# Usage:
#   scripts/build-dotnet.sh bindings
#       Build the host cdylib and regenerate dotnet/WriteMoreBetter/Generated/.
#   scripts/build-dotnet.sh native [RID]
#       Build the cdylib for RID (default: the host's) and stage it in
#       dotnet/WriteMoreBetter/runtimes/RID/native/. RIDs: win-x64 win-arm64 osx-arm64
#       osx-x64 linux-x64 linux-arm64.
#   scripts/build-dotnet.sh pack VERSION OUT_DIR
#       Pack WriteMoreBetter.VERSION.nupkg and writemorebetter-dotnet-VERSION.zip into OUT_DIR
#       from the generated sources and every runtimes/RID/native/ staged so far.
#   scripts/build-dotnet.sh test DATA_DIR [NUPKG_DIR]
#       Run the xUnit smoke test against the package in NUPKG_DIR (default: dist/dotnet) with
#       the data binaries in DATA_DIR. The test restores the package the way an app does.
#
# Requires: cargo (with the RID's Rust target), the .NET 8+ SDK for pack and test, and for
# `bindings` uniffi-bindgen-cs at UNIFFI_BINDGEN_CS_TAG (installed with
#   cargo install uniffi-bindgen-cs --git https://github.com/NordSecurity/uniffi-bindgen-cs \
#       --tag v0.12.0+v0.32.0
# ). Every cargo build is --locked against the committed Cargo.lock.
set -euo pipefail

cd "$(dirname "$0")/.."

UNIFFI_BINDGEN_CS_TAG="v0.12.0+v0.32.0"
CRATE="writemorebetter-swift"
CRATE_LIB="writemorebetter_swift"
PROJECT_DIR="dotnet/WriteMoreBetter"
GENERATED="${PROJECT_DIR}/Generated"
TESTS_DIR="dotnet/WriteMoreBetter.Tests"

usage() {
    sed -n '2,29p' "$0" | sed 's/^# \{0,1\}//'
}

host_rid() {
    local os arch
    case "$(uname -s)" in
        Darwin) os=osx ;;
        Linux) os=linux ;;
        MINGW* | MSYS* | CYGWIN* | Windows_NT) os=win ;;
        *) echo "error: unsupported host OS $(uname -s)" >&2; exit 1 ;;
    esac
    case "$(uname -m)" in
        x86_64 | amd64) arch=x64 ;;
        arm64 | aarch64) arch=arm64 ;;
        *) echo "error: unsupported host architecture $(uname -m)" >&2; exit 1 ;;
    esac
    echo "${os}-${arch}"
}

# The Rust target triple and native file name for a .NET runtime identifier.
rid_target() {
    case "$1" in
        win-x64) echo x86_64-pc-windows-msvc ;;
        win-arm64) echo aarch64-pc-windows-msvc ;;
        osx-arm64) echo aarch64-apple-darwin ;;
        osx-x64) echo x86_64-apple-darwin ;;
        linux-x64) echo x86_64-unknown-linux-gnu ;;
        linux-arm64) echo aarch64-unknown-linux-gnu ;;
        *) echo "error: unknown RID $1" >&2; exit 2 ;;
    esac
}

rid_lib() {
    case "$1" in
        win-*) echo "${CRATE_LIB}.dll" ;;
        osx-*) echo "lib${CRATE_LIB}.dylib" ;;
        linux-*) echo "lib${CRATE_LIB}.so" ;;
    esac
}

# An absolute path the native tools understand: on Windows (Git Bash) a C:/... path, not /c/...
abs_path() {
    local dir
    dir=$(cd "$1" && pwd)
    if command -v cygpath >/dev/null; then
        cygpath -m "$dir"
    else
        echo "$dir"
    fi
}

crate_version() {
    sed -n 's/^version = "\(.*\)"/\1/p' swift/Cargo.toml | head -n1
}

build_native() {
    local rid=$1 target lib
    target=$(rid_target "$rid")
    lib=$(rid_lib "$rid")
    local -a extra_env=()
    case "$rid" in
        # Link the C runtime statically, so the DLL needs no Visual C++ redistributable on the
        # user's machine. cc-rs follows the target feature, so the oniguruma C code uses /MT too.
        win-*) extra_env=("CARGO_TARGET_$(echo "$target" | tr 'a-z-' 'A-Z_')_RUSTFLAGS=-C target-feature=+crt-static") ;;
        # The same minimum macOS as the XCFramework's slices.
        osx-*) extra_env=("MACOSX_DEPLOYMENT_TARGET=12.0") ;;
    esac
    echo "==> building ${CRATE} for ${rid} (${target})" >&2
    env ${extra_env[@]+"${extra_env[@]}"} \
        cargo build --locked --release -p "$CRATE" --lib --target "$target" >&2
    local out="${PROJECT_DIR}/runtimes/${rid}/native"
    mkdir -p "$out"
    cp "target/${target}/release/${lib}" "$out/${lib}"
    echo "$out/${lib}"
}

cmd_bindings() {
    if ! command -v uniffi-bindgen-cs >/dev/null; then
        echo "error: uniffi-bindgen-cs not found; install ${UNIFFI_BINDGEN_CS_TAG} (see --help)" >&2
        exit 1
    fi
    local have
    have=$(uniffi-bindgen-cs --version | awk '{print $2}')
    if [ "v${have}" != "$UNIFFI_BINDGEN_CS_TAG" ]; then
        echo "error: uniffi-bindgen-cs is ${have}, need ${UNIFFI_BINDGEN_CS_TAG#v}" >&2
        exit 1
    fi
    local rid lib
    rid=$(host_rid)
    lib=$(build_native "$rid")
    rm -rf "$GENERATED"
    mkdir -p "$GENERATED"
    # --no-format: the output must not depend on whether CSharpier is installed.
    uniffi-bindgen-cs --library "$lib" --crate "$CRATE_LIB" \
        --config dotnet/uniffi.toml --out-dir "$GENERATED" --no-format
    echo "bindings: $(ls "$GENERATED"/*.cs)"
}

cmd_native() {
    local rid=${1:-$(host_rid)}
    build_native "$rid" >/dev/null
    echo "native: ${PROJECT_DIR}/runtimes/${rid}/native/$(rid_lib "$rid")"
}

cmd_pack() {
    local version=${1:?pack needs VERSION} out=${2:?pack needs OUT_DIR}
    if [ "$version" != "$(crate_version)" ]; then
        echo "error: version $version does not match swift/Cargo.toml ($(crate_version))" >&2
        exit 1
    fi
    if ! ls "${PROJECT_DIR}"/runtimes/*/native/* >/dev/null 2>&1; then
        echo "error: no native libraries staged; run '$0 native RID' first" >&2
        exit 1
    fi
    mkdir -p "$out"
    out=$(abs_path "$out")

    dotnet pack "${PROJECT_DIR}/WriteMoreBetter.csproj" -c Release -p:PackageOutputPath="$out/" -p:Version="$version"

    # The plain archive: the generated sources and every staged native library, for apps that
    # compile the binding in instead of referencing the package.
    local stage
    stage=$(mktemp -d)
    mkdir -p "$stage/bindings" "$stage/licenses"
    cp "$GENERATED"/*.cs "$stage/bindings/"
    cp -R "${PROJECT_DIR}/runtimes" "$stage/runtimes"
    cp NOTICE LICENSE-MIT LICENSE-APACHE "$stage/"
    cp style/data/licenses/* "$stage/licenses/"
    rm -f "$out/writemorebetter-dotnet-${version}.zip"
    (cd "$stage" && zip -qrX "$out/writemorebetter-dotnet-${version}.zip" \
        bindings runtimes NOTICE LICENSE-MIT LICENSE-APACHE licenses)
    rm -rf "$stage"
    echo "packed:"
    ls -l "$out"/WriteMoreBetter.*.nupkg "$out"/writemorebetter-dotnet-*.zip
    unzip -l "$out/writemorebetter-dotnet-${version}.zip"
}

cmd_test() {
    local data=${1:?test needs DATA_DIR} feed=${2:-dist/dotnet}
    data=$(abs_path "$data")
    feed=$(abs_path "$feed")
    local version
    version=$(crate_version)
    # A package cache private to this run, so a package rebuilt at the same version is never
    # served from ~/.nuget/packages.
    local packages="dotnet/.packages"
    rm -rf "$packages"
    WMB_DATA_DIR="$data" dotnet test "${TESTS_DIR}/WriteMoreBetter.Tests.csproj" -c Release \
        -p:WmbVersion="$version" -p:WmbFeed="$feed" -p:RestorePackagesPath="$(abs_path .)/$packages" \
        --logger "console;verbosity=normal"
}

case "${1:-}" in
    bindings) shift; cmd_bindings "$@" ;;
    native) shift; cmd_native "$@" ;;
    pack) shift; cmd_pack "$@" ;;
    test) shift; cmd_test "$@" ;;
    -h | --help | help) usage ;;
    *) usage >&2; exit 2 ;;
esac
