#!/usr/bin/env bash
# Deterministic offline Android APK builder for OmniBook (arm64-v8a).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_DIR="$ROOT/android"
BUILD_DIR="$ANDROID_DIR/build"
DIST_DIR="$ROOT/dist"

SDK="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/Android/Sdk}}"
NDK_DIR="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -n 1)}"
BUILD_TOOLS="$(ls -d "$SDK"/build-tools/* 2>/dev/null | sort -V | tail -n 1)"
PLATFORM_JAR="$SDK/platforms/android-35/android.jar"
if [[ ! -f "$PLATFORM_JAR" ]]; then
  PLATFORM_JAR="$(ls -d "$SDK"/platforms/android-*/android.jar 2>/dev/null | sort -V | tail -n 1)"
fi

for required in "$NDK_DIR" "$BUILD_TOOLS" "$PLATFORM_JAR"; do
  if [[ ! -e "$required" ]]; then
    echo "Missing Android SDK/NDK component: $required" >&2
    exit 1
  fi
done

NDK_BIN="$NDK_DIR/toolchains/llvm/prebuilt/linux-x86_64/bin"
AAPT2="$BUILD_TOOLS/aapt2"
D8="$BUILD_TOOLS/d8"
ZIPALIGN="$BUILD_TOOLS/zipalign"
APKSIGNER="$BUILD_TOOLS/apksigner"
KEYSTORE="${OMNIBOOK_KEYSTORE:-$HOME/.android/omnibook-debug.keystore}"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1)"
APK_OUT="$DIST_DIR/omnibook-v${VERSION}-arm64.apk"

mkdir -p "$BUILD_DIR/res_flat" "$BUILD_DIR/gen" "$BUILD_DIR/classes" "$BUILD_DIR/dex" "$BUILD_DIR/apk_stage/lib/arm64-v8a" "$DIST_DIR"

echo "[1/6] Compiling libomnibook.so for aarch64-linux-android (release)..."
(
  cd "$ROOT"
  CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
  CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android24-clang" \
  CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" \
  CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android24-clang" \
  AR_aarch64_linux_android="$NDK_BIN/llvm-ar" \
  cargo build --lib --release --target aarch64-linux-android --offline
)

SO_PATH="$ROOT/target/aarch64-linux-android/release/libomnibook.so"
if [[ ! -f "$SO_PATH" ]]; then
  echo "Expected shared library not found: $SO_PATH" >&2
  exit 1
fi

echo "[2/6] Compiling Android resources with aapt2..."
rm -rf "$BUILD_DIR/res_flat" && mkdir -p "$BUILD_DIR/res_flat"
"$AAPT2" compile --dir "$ANDROID_DIR/res" -o "$BUILD_DIR/res_flat/resources.zip"
"$AAPT2" link \
  -o "$BUILD_DIR/base.apk" \
  -I "$PLATFORM_JAR" \
  --manifest "$ANDROID_DIR/AndroidManifest.xml" \
  --java "$BUILD_DIR/gen" \
  "$BUILD_DIR/res_flat/resources.zip"

echo "[3/6] Compiling OmniBookActivity.java and building classes.dex..."
rm -rf "$BUILD_DIR/classes" "$BUILD_DIR/dex" && mkdir -p "$BUILD_DIR/classes" "$BUILD_DIR/dex"
javac --release 11 \
  -classpath "$PLATFORM_JAR" \
  -d "$BUILD_DIR/classes" \
  "$ANDROID_DIR/java/com/deivit/omnibook/OmniBookActivity.java" \
  "$BUILD_DIR/gen/com/deivit/omnibook/R.java"
"$D8" --min-api 24 --lib "$PLATFORM_JAR" --output "$BUILD_DIR/dex" \
  "$BUILD_DIR/classes/com/deivit/omnibook/"*.class

echo "[4/6] Assembling APK with classes.dex and lib/arm64-v8a/libomnibook.so..."
cp "$BUILD_DIR/base.apk" "$BUILD_DIR/unaligned.apk"
cp "$BUILD_DIR/dex/classes.dex" "$BUILD_DIR/apk_stage/classes.dex"
cp "$SO_PATH" "$BUILD_DIR/apk_stage/lib/arm64-v8a/libomnibook.so"
(
  cd "$BUILD_DIR/apk_stage"
  python3 - "$BUILD_DIR/unaligned.apk" << 'PY'
import sys, zipfile
apk = sys.argv[1]
with zipfile.ZipFile(apk, 'a') as zf:
    zf.write('classes.dex', 'classes.dex', compress_type=zipfile.ZIP_DEFLATED)
    zf.write('lib/arm64-v8a/libomnibook.so', 'lib/arm64-v8a/libomnibook.so', compress_type=zipfile.ZIP_STORED)
PY
)

echo "[5/6] Aligning and signing APK..."
if "$ZIPALIGN" -P 16 -f 4 "$BUILD_DIR/unaligned.apk" "$BUILD_DIR/aligned.apk" 2>/dev/null; then
  true
else
  "$ZIPALIGN" -p -f 4 "$BUILD_DIR/unaligned.apk" "$BUILD_DIR/aligned.apk"
fi

if [[ ! -f "$KEYSTORE" ]]; then
  mkdir -p "$(dirname "$KEYSTORE")"
  keytool -genkeypair -v \
    -keystore "$KEYSTORE" \
    -storepass android \
    -alias omnibookdebug \
    -keypass android \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=OmniBook Debug, O=Deivit, C=AR"
fi

"$APKSIGNER" sign \
  --ks "$KEYSTORE" \
  --ks-pass pass:android \
  --key-pass pass:android \
  --ks-key-alias omnibookdebug \
  --out "$APK_OUT" \
  "$BUILD_DIR/aligned.apk"

echo "[6/6] Verifying signed APK..."
"$APKSIGNER" verify --print-certs "$APK_OUT"
"$AAPT2" dump badging "$APK_OUT" | head -n 12
ls -lh "$APK_OUT"
