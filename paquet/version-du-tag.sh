#!/usr/bin/env bash
# Donne a l'application la version du tag. Lance par GitHub, voir construire.yml.
# Usage : paquet/version-du-tag.sh 2026.12.7
set -euo pipefail
cd "$(dirname "$0")/.."

TAG="$1"
if ! [[ "$TAG" =~ ^20[0-9]{2}\.([1-9]|1[0-2])\.(0|[1-9][0-9]?)$ ]]; then
  echo "::error::Tag $TAG refuse : attendu annee.mois.iteration sans zero devant, ex. 2027.1.1"
  exit 1
fi
sed -i "0,/^version = .*/s//version = \"$TAG\"/" Cargo.toml
echo "✅ $(grep -m 1 '^version = ' Cargo.toml)"
