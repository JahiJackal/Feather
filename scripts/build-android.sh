#!/usr/bin/env bash
# ARM64 NativeActivity preview for Linux hosts. Never use this test key for distribution.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:?Set ANDROID_HOME to your Android SDK}"
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to your Android NDK}"
export PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$ANDROID_HOME/build-tools/35.0.0:$PATH"
export CC_aarch64_linux_android=aarch64-linux-android24-clang
export AR_aarch64_linux_android=llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

out="$PWD/target/android"
mkdir -p "$out"
stage=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/res/drawable-nodpi" "$stage/lib/arm64-v8a"
cargo build --locked --release --target-dir target --target aarch64-linux-android -p feather-android
llvm-strip -o "$stage/lib/arm64-v8a/libfeather_android.so" \
    target/aarch64-linux-android/release/libfeather_android.so
platform="$ANDROID_HOME/platforms/android-35/android.jar"
mkdir "$stage/classes"
javac --release 11 -classpath "$platform" -d "$stage/classes" crates/feather-android/*.java
d8 --min-api 24 --lib "$platform" --output "$stage" "$stage"/classes/io/github/jahijackal/feather/preview/*.class
cp assets/icon.png "$stage/res/drawable-nodpi/icon.png"
aapt2 compile --dir "$stage/res" -o "$stage/resources.zip"
aapt2 link -I "$platform" \
    --manifest crates/feather-android/AndroidManifest.xml -o "$stage/base.apk" "$stage/resources.zip"
(cd "$stage" && zip -q -0 base.apk classes.dex lib/arm64-v8a/libfeather_android.so)
zipalign -P 16 4 "$stage/base.apk" "$stage/aligned.apk"

key="$out/preview.p12"
if [[ ! -f "$key" ]]; then
    (umask 077
     keytool -genkeypair -keystore "$key" -storepass android -keypass android \
        -alias preview -dname "CN=Feather Android Preview" -keyalg RSA -validity 3650)
fi
apksigner sign --ks "$key" --ks-pass pass:android --out "$stage/Feather.apk" "$stage/aligned.apk"
apksigner verify --verbose "$stage/Feather.apk"
zipalign -c -P 16 4 "$stage/Feather.apk"
mv "$stage/Feather.apk" "$out/Feather.apk"
echo "$out/Feather.apk"
