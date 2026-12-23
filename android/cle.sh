#!/usr/bin/env bash
# Cree la cle de signature Android et la confie a GitHub. A faire une seule fois.
# Android n'accepte une mise a jour que si elle est signee par la meme cle.
# Usage : ./android/cle.sh   (envoi automatique si gh est installe, sinon a la main)
set -euo pipefail
cd "$(dirname "$0")/.."

DOSSIER="$HOME/.config/calendrier-auto"
CLE="$DOSSIER/android.p12"
MDP="$DOSSIER/android.mdp"

ok() { echo "✅ $*"; }
ko() { echo "❌ $*" >&2; exit 1; }

echo "[1/3] Verification"
command -v keytool >/dev/null || ko "sudo apt install openjdk-21-jdk-headless"
command -v openssl >/dev/null || ko "sudo apt install openssl"
DEPOT="$(gh repo view --json nameWithOwner --jq .nameWithOwner 2>/dev/null || true)"
ok "outils presents${DEPOT:+, depot $DEPOT}"

echo "[2/3] Cle"
umask 077
if [ -f "$CLE" ] && [ -f "$MDP" ]; then
  ok "deja creee : $CLE"
elif [ -e "$CLE" ] || [ -e "$MDP" ]; then
  ko "$DOSSIER est incomplet : remettez android.p12 et android.mdp depuis votre sauvegarde"
else
  mkdir -p "$DOSSIER"
  openssl rand -hex 24 > "$MDP"
  keytool -genkeypair -keystore "$CLE" -storetype PKCS12 -storepass:file "$MDP" \
    -alias calendrier -keyalg RSA -keysize 4096 -validity 20000 -dname "CN=Calendrier Automatique" \
    || { rm -f "$CLE" "$MDP"; ko "creation de la cle"; }
  ok "creee : $CLE"
fi

echo "[3/3] Secrets GitHub"
if [ -n "$DEPOT" ]; then
  base64 -w0 "$CLE" | gh secret set CLE_ANDROID_B64
  tr -d '\n' < "$MDP" | gh secret set CLE_ANDROID_MDP
  ok "CLE_ANDROID_B64 et CLE_ANDROID_MDP enregistres"
else
  base64 -w0 "$CLE" > "$DOSSIER/CLE_ANDROID_B64.txt"
  tr -d '\n' < "$MDP" > "$DOSSIER/CLE_ANDROID_MDP.txt"
  cat <<FIN
gh est absent ou n'est pas connecte : ajoutez les deux secrets a la main.
Sur le site de GitHub : depot > Settings > Secrets and variables > Actions > New repository secret

  Nom                Valeur : contenu du fichier
  CLE_ANDROID_B64    $DOSSIER/CLE_ANDROID_B64.txt
  CLE_ANDROID_MDP    $DOSSIER/CLE_ANDROID_MDP.txt
FIN
fi
echo "Sauvegardez $DOSSIER : sans lui, il faudrait desinstaller l'application pour la mettre a jour."
