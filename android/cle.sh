#!/usr/bin/env bash
# Cree la cle de signature Android et la confie a GitHub. A faire une seule fois.
# Android n'accepte une mise a jour que si elle est signee par la meme cle.
# Usage : ./android/cle.sh   (gh doit etre connecte et le depot deja cree)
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
command -v gh >/dev/null || ko "sudo apt install gh, puis gh auth login"
gh repo view --json nameWithOwner --jq .nameWithOwner || ko "depot GitHub introuvable depuis ce dossier"
ok "outils presents"

echo "[2/3] Cle"
if [ -f "$CLE" ] && [ -f "$MDP" ]; then
  ok "deja creee : $CLE"
elif [ -e "$CLE" ] || [ -e "$MDP" ]; then
  ko "$DOSSIER est incomplet : remettez android.p12 et android.mdp depuis votre sauvegarde"
else
  umask 077
  mkdir -p "$DOSSIER"
  openssl rand -hex 24 > "$MDP"
  keytool -genkeypair -keystore "$CLE" -storetype PKCS12 -storepass:file "$MDP" \
    -alias calendrier -keyalg RSA -keysize 4096 -validity 20000 -dname "CN=Calendrier Automatique"
  ok "creee : $CLE"
fi

echo "[3/3] Envoi a GitHub (secrets chiffres, illisibles ensuite)"
base64 -w0 "$CLE" | gh secret set CLE_ANDROID_B64
tr -d '\n' < "$MDP" | gh secret set CLE_ANDROID_MDP
ok "secrets CLE_ANDROID_B64 et CLE_ANDROID_MDP enregistres"
echo "Sauvegardez $DOSSIER : sans lui, il faudrait desinstaller l'application pour la mettre a jour."
