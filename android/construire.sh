#!/usr/bin/env bash
# Construit l'APK Android dans dist/, avec les seuls outils du SDK (ni Gradle, ni bibliotheque).
# Usage : ./android/construire.sh
# Outils : SDK Android (ANDROID_HOME), NDK (ANDROID_NDK_HOME), kotlinc, Java 17 ou plus.
# Signature : CLE_ANDROID (fichier) et CLE_ANDROID_MDP, crees par android/cle.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

API=36        # SDK utilise pour compiler
API_MIN=29    # Android 10
# 34 : au-dela, Android dessine l'application sous ses barres d'etat et de navigation.
API_CIBLE=34
ABI="arm64-v8a"
CIBLE="aarch64-linux-android"
NOM="calendrier-auto"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
IFS=. read -r AN MOIS ITERATION <<< "$VERSION"
CODE=$((AN * 10000 + MOIS * 100 + ITERATION))   # 2026.12.6 -> 20261206
SORTIE="${CARGO_TARGET_DIR:-target}"

ok() { echo "✅ $*"; }
ko() { echo "❌ $*" >&2; exit 1; }

echo "[1/5] Verification des outils"
[ -d "${ANDROID_HOME:-}" ] || ko "ANDROID_HOME doit indiquer le SDK Android"
JAR="$ANDROID_HOME/platforms/android-$API/android.jar"
[ -f "$JAR" ] || ko "sdkmanager 'platforms;android-$API'"
OUTILS="$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 -name "$API.*" 2>/dev/null | sort -V | tail -n 1)"
[ -n "$OUTILS" ] || ko "sdkmanager 'build-tools;$API.0.0'"
NDK="${ANDROID_NDK_HOME:-$(find "$ANDROID_HOME/ndk" -mindepth 1 -maxdepth 1 2>/dev/null | sort -V | tail -n 1)}"
LIEUR="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/$CIBLE$API_MIN-clang"
[ -x "$LIEUR" ] || ko "NDK introuvable : sdkmanager --install 'ndk;27.3.13750724'"
command -v kotlinc >/dev/null || ko "kotlinc introuvable (https://kotlinlang.org/docs/command-line.html)"
command -v keytool >/dev/null || ko "sudo apt install openjdk-21-jdk-headless"
command -v zip >/dev/null || ko "sudo apt install zip"
[ -d "$(rustc --print sysroot)/lib/rustlib/$CIBLE" ] || ko "rustup target add $CIBLE"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
mkdir -p dist
ok "outils presents, version $VERSION ($CODE)"

echo "[2/5] Coeur Rust"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$LIEUR"
# Pages de 16 Ko : exigees par certains telephones recents.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --package calendrier-coeur --target "$CIBLE" --profile android
install -Dm755 "$SORTIE/$CIBLE/android/libcalendrier.so" "$T/apk/lib/$ABI/libcalendrier.so"
ok "libcalendrier.so"

echo "[3/5] Interface Kotlin"
kotlinc android/src -classpath "$JAR" -no-jdk -jvm-target 17 -include-runtime -d "$T/classes.jar"
"$OUTILS/d8" --release --min-api "$API_MIN" --lib "$JAR" --output "$T/apk" "$T/classes.jar"
ok "classes.dex"

echo "[4/5] Assemblage"
"$OUTILS/aapt2" compile --dir android/res -o "$T/res.zip"
"$OUTILS/aapt2" link -I "$JAR" --manifest android/AndroidManifest.xml \
  --min-sdk-version "$API_MIN" --target-sdk-version "$API_CIBLE" \
  --version-code "$CODE" --version-name "$VERSION" -o "$T/brut.apk" "$T/res.zip"
(cd "$T/apk" && zip -qr "$T/brut.apk" classes*.dex lib)
"$OUTILS/zipalign" 4 "$T/brut.apk" "$T/aligne.apk"
ok "ressources et code reunis"

echo "[5/5] Signature"
APK="dist/${NOM}_$VERSION.apk"
if [ -n "${CLE_ANDROID:-}" ]; then
  [ -f "$CLE_ANDROID" ] || ko "cle introuvable : $CLE_ANDROID"
  : "${CLE_ANDROID_MDP:?mot de passe de la cle manquant}"
  # Un secret colle a la main peut finir par un retour a la ligne.
  CLE_ANDROID_MDP="$(tr -d '[:space:]' <<< "$CLE_ANDROID_MDP")"
else
  # Chaque machine a sa propre cle d'essai : cet APK ne pourra pas remplacer le vrai.
  echo "Pas de cle (voir android/cle.sh) : APK d'essai, a ne pas publier."
  APK="dist/${NOM}_${VERSION}_essai.apk"
  CLE_ANDROID="$T/essai.p12"
  CLE_ANDROID_MDP="essai-essai"
  keytool -genkeypair -keystore "$CLE_ANDROID" -storetype PKCS12 -storepass "$CLE_ANDROID_MDP" \
    -alias calendrier -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Essai" 2>/dev/null
fi
export CLE_ANDROID_MDP
"$OUTILS/apksigner" sign --ks "$CLE_ANDROID" --ks-pass env:CLE_ANDROID_MDP --out "$APK" "$T/aligne.apk"
"$OUTILS/apksigner" verify "$APK" || ko "signature refusee"
rm -f "$APK.idsig"
ok "$APK"
