#!/usr/bin/env bash
# Builds a signed APK with the Android SDK/NDK alone (no Gradle). Needs KEYSTORE_FILE and KEYSTORE_PASS.
set -euo pipefail
cd "$(dirname "$0")"
SDK=$ANDROID_HOME; BT=$SDK/build-tools/36.0.0; JAR=$SDK/platforms/android-36/android.jar
LLVM=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin; MIN=26; VERSION=${VERSION:-1}
OUT=build; rm -rf $OUT; mkdir -p $OUT/apk/lib $OUT/classes
for t in aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a x86_64-linux-android:x86_64; do
  rust=${t%%:*}; abi=${t##*:}; cc=${rust/armv7-/armv7a-}$MIN-clang; key=$(echo "$rust" | tr 'a-z-' 'A-Z_')
  env "CARGO_TARGET_${key}_LINKER=$LLVM/$cc" "CARGO_TARGET_${key}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384" cargo build --release --locked --lib --target "$rust"
  mkdir -p "$OUT/apk/lib/$abi"; cp "target/$rust/release/libpapercore.so" "$OUT/apk/lib/$abi/"
done
"$BT/aapt2" compile --dir android/res -o $OUT/res.zip
"$BT/aapt2" link -o $OUT/base.apk -I "$JAR" --manifest android/AndroidManifest.xml -A android/assets \
  --min-sdk-version $MIN --target-sdk-version 34 --version-code "$VERSION" --version-name "0.$VERSION" $OUT/res.zip
javac -source 11 -target 11 -Xlint:-options -classpath "$JAR" -d $OUT/classes $(find android/java -name '*.java')
"$BT/d8" --release --lib "$JAR" --min-api $MIN --output $OUT/apk $(find $OUT/classes -name '*.class')
cp $OUT/base.apk $OUT/unaligned.apk
(cd $OUT/apk && zip -q ../unaligned.apk classes.dex && zip -q -0 -r ../unaligned.apk lib)
"$BT/zipalign" -P 16 -f 4 $OUT/unaligned.apk $OUT/aligned.apk
"$BT/apksigner" sign --ks "$KEYSTORE_FILE" --ks-pass env:KEYSTORE_PASS --ks-key-alias paper --out $OUT/paper-trader.apk $OUT/aligned.apk
"$BT/zipalign" -c -P 16 4 $OUT/paper-trader.apk
"$BT/apksigner" verify --min-sdk-version $MIN $OUT/paper-trader.apk
ls -la $OUT/paper-trader.apk
