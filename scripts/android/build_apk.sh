#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-1.4.2}"

# Auto-discover Android SDK, NDK, Build Tools, and Platform JAR
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
if [ ! -d "$SDK" ]; then
    echo "ERROR: Android SDK not found at $SDK" >&2
    exit 1
fi

NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -n1)}"
BUILD_TOOLS="$(ls -d "$SDK"/build-tools/* 2>/dev/null | sort -V | tail -n1)"
PLATFORM_DIR="$(ls -d "$SDK"/platforms/android-* 2>/dev/null | sort -V | tail -n1)"
ANDROID_JAR="$PLATFORM_DIR/android.jar"

echo "Using SDK=$SDK"
echo "Using NDK=$NDK"
echo "Using BUILD_TOOLS=$BUILD_TOOLS"
echo "Using ANDROID_JAR=$ANDROID_JAR"

# 1. Cross-compile pure-Rust Lumify Android library for arm64-v8a (API 26 = Android 8.0..16 compat!)
TC="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
if [ -x "$TC/aarch64-linux-android26-clang" ]; then
    CLANG_BIN="$TC/aarch64-linux-android26-clang"
else
    CLANG_BIN="$(ls "$TC"/aarch64-linux-android*-clang 2>/dev/null | grep -vF '++' | sort -V | head -n1)"
fi
CLANGXX_BIN="${CLANG_BIN}++"

export CC_aarch64_linux_android="$CLANG_BIN"
export CXX_aarch64_linux_android="$CLANGXX_BIN"
export AR_aarch64_linux_android="$TC/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CLANG_BIN"

echo "==> Compiling pure-Rust liblumify_android.so (aarch64-linux-android --release)..."
cargo build \
    --manifest-path "$ROOT_DIR/crates/lumify-android/Cargo.toml" \
    --target aarch64-linux-android \
    --release

SO_PATH="$ROOT_DIR/crates/lumify-android/target/aarch64-linux-android/release/liblumify_android.so"
if [ ! -f "$SO_PATH" ]; then
    echo "ERROR: Expected shared library not found at $SO_PATH" >&2
    exit 1
fi

# 2. Stage resources, Java activity, and native libs
WORK="$ROOT_DIR/target/android-apk-work"
rm -rf "$WORK"
mkdir -p "$WORK/res/mipmap-xxxhdpi" "$WORK/compiled-res" "$WORK/classes" "$WORK/dex" "$WORK/apk-stage/lib/arm64-v8a" "$ROOT_DIR/dist"

cp "$ROOT_DIR/crates/lumify-desktop/assets/lumify-icon.png" "$WORK/res/mipmap-xxxhdpi/ic_launcher.png"
cp "$SO_PATH" "$WORK/apk-stage/lib/arm64-v8a/liblumify_android.so"

# 3. Compile Android resources & link base APK via aapt2
echo "==> Compiling Android resources with aapt2..."
"$BUILD_TOOLS/aapt2" compile --dir "$WORK/res" -o "$WORK/compiled-res/res.zip"
"$BUILD_TOOLS/aapt2" link \
    -o "$WORK/unaligned.apk" \
    -I "$ANDROID_JAR" \
    --manifest "$ROOT_DIR/android/AndroidManifest.xml" \
    --version-name "$VERSION" \
    --auto-add-overlay \
    "$WORK/compiled-res/res.zip"

# 4. Compile LumifyActivity.java -> classes.dex via javac + d8
echo "==> Compiling LumifyActivity.java -> classes.dex..."
javac --release 11 \
    -classpath "$ANDROID_JAR" \
    -d "$WORK/classes" \
    "$ROOT_DIR/android/src/com/lumistudio/lumify/LumifyActivity.java"

"$BUILD_TOOLS/d8" \
    --min-api 26 \
    --lib "$ANDROID_JAR" \
    --output "$WORK/dex" \
    $(find "$WORK/classes" -name '*.class')

cp "$WORK/dex/classes.dex" "$WORK/apk-stage/classes.dex"

# 5. Bundle classes.dex + lib/arm64-v8a/*.so into the APK, zipalign, and sign!
echo "==> Bundling, aligning, and signing APK..."
(
    cd "$WORK/apk-stage"
    python3 - "$WORK/unaligned.apk" <<'PY'
import sys, zipfile, pathlib
apk_path = sys.argv[1]
with zipfile.ZipFile(apk_path, 'a', compression=zipfile.ZIP_DEFLATED) as zf:
    zf.write('classes.dex', 'classes.dex')
    for so in sorted(pathlib.Path('lib').rglob('*.so')):
        zf.write(so, so.as_posix())
PY
)

OUT_APK="$ROOT_DIR/dist/Lumify-Android-v${VERSION}.apk"
"$BUILD_TOOLS/zipalign" -f -p 4 "$WORK/unaligned.apk" "$WORK/aligned.apk"

KEYSTORE="${LUMIFY_ANDROID_KEYSTORE:-$HOME/.android/lumify-debug.keystore}"
mkdir -p "$(dirname "$KEYSTORE")"
if [ ! -f "$KEYSTORE" ]; then
    keytool -genkeypair -v \
        -keystore "$KEYSTORE" \
        -storepass lumify123 \
        -keypass lumify123 \
        -alias lumify \
        -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=Lumi Studio, OU=Lumify, O=Lumi Studio, C=TR"
fi

"$BUILD_TOOLS/apksigner" sign \
    --ks "$KEYSTORE" \
    --ks-key-alias lumify \
    --ks-pass pass:lumify123 \
    --key-pass pass:lumify123 \
    --out "$OUT_APK" \
    "$WORK/aligned.apk"

"$BUILD_TOOLS/apksigner" verify --verbose "$OUT_APK"
ls -lh "$OUT_APK"
echo "APK_BUILD_SUCCESS: $OUT_APK"
