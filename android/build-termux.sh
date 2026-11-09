#!/bin/bash
set -e

BUILD_DIR="/data/data/com.termux/files/home/antigravity-apk-build"
SDK_JAR="/data/data/com.termux/files/home/android-sdk/android.jar"
OUTPUT_APK="/sdcard/Antigravity.apk"

cd "$BUILD_DIR"

rm -rf gen obj bin
mkdir -p gen obj bin

echo "1. Gerando R.java via aapt..."
aapt package -f -m -J gen -M AndroidManifest.xml -S res -I "$SDK_JAR"

SHIZUKU_CP="/data/data/com.termux/files/home/shizuku-libs/api.jar:/data/data/com.termux/files/home/shizuku-libs/provider.jar:/data/data/com.termux/files/home/shizuku-libs/aidl.jar:/data/data/com.termux/files/home/shizuku-libs/shared.jar"

echo "2. Compilando código Java..."
javac -cp "$SDK_JAR:$SHIZUKU_CP" -d obj gen/com/antigravity/mobile/R.java src/com/antigravity/mobile/*.java

echo "3. Gerando classes.dex via d8..."
d8 obj/com/antigravity/mobile/*.class /data/data/com.termux/files/home/shizuku-libs/*.jar --output bin/

echo "4. Empacotando APK com recursos, assets e libs nativas..."
aapt package -f -M AndroidManifest.xml -S res -A assets -I "$SDK_JAR" -F bin/unaligned.apk
cd bin
aapt add unaligned.apk classes.dex
cd "$BUILD_DIR"
aapt add bin/unaligned.apk lib/arm64-v8a/libagy_server.so lib/arm64-v8a/libagy.so lib/arm64-v8a/libadb.so

echo "5. Alinhando APK (zipalign)..."
zipalign -f -p 4 bin/unaligned.apk bin/aligned.apk

echo "6. Criando chave de assinatura..."
KEYSTORE="$BUILD_DIR/release.keystore"
if [ ! -f "$KEYSTORE" ]; then
    keytool -genkey -v -keystore "$KEYSTORE" -alias antigravity \
        -keyalg RSA -keysize 2048 -validity 10000 \
        -storepass antigravity -keypass antigravity \
        -dname "CN=Antigravity, OU=Mobile, O=AI, L=BR, S=BR, C=BR"
fi

echo "7. Assinando APK com apksigner (V1 + V2 + V3)..."
apksigner sign --ks "$KEYSTORE" --ks-pass pass:antigravity --key-pass pass:antigravity \
    --v1-signing-enabled true --v2-signing-enabled true --v3-signing-enabled true \
    --out "$OUTPUT_APK" bin/aligned.apk

echo "8. Verificando assinatura detalhada..."
apksigner verify -v "$OUTPUT_APK"

cp "$OUTPUT_APK" /sdcard/Download/Antigravity.apk
cp "$OUTPUT_APK" /data/data/com.termux/files/home/antigravity-app/public/Antigravity.apk

echo "SUCESSO! APK gerado com sucesso em: $OUTPUT_APK"
ls -lh "$OUTPUT_APK"
