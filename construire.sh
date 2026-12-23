#!/usr/bin/env bash
# Construit les livrables dans dist/ : paquet .deb, executable Windows et son installateur.
# Usage : ./construire.sh [linux|windows|tout]   (Android : ./android/construire.sh)
# La premiere compilation telecharge et compile wxWidgets : comptez un moment.
set -euo pipefail
cd "$(dirname "$0")"

CIBLE="${1:-tout}"
NOM="calendrier-auto"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
WIN="x86_64-pc-windows-gnu"
SORTIE="${CARGO_TARGET_DIR:-target}"

ok() { echo "✅ $*"; }
ko() { echo "❌ $*" >&2; exit 1; }

echo "[1/4] Verification des outils"
case "$CIBLE" in linux|windows|tout) ;; *) ko "cible inconnue : $CIBLE" ;; esac
command -v cargo >/dev/null || ko "cargo introuvable (https://rustup.rs)"
command -v cmake >/dev/null || ko "sudo apt install cmake ninja-build g++ libclang-dev"
pkg-config --exists gtk+-3.0 || ko "sudo apt install libgtk-3-dev libpng-dev libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev"
if [ "$CIBLE" != linux ]; then
  command -v x86_64-w64-mingw32-gcc >/dev/null || ko "sudo apt install gcc-mingw-w64-x86-64"
  command -v makensis >/dev/null || ko "sudo apt install nsis"
  command -v cargo-zigbuild >/dev/null || ko "pip install cargo-zigbuild ziglang==0.14.1"
  [ -d "$(rustc --print sysroot)/lib/rustlib/$WIN" ] || ko "rustup target add $WIN"
  # Zig 0.15 et suivants n'ont plus vswscanf, dont wxWidgets a besoin.
  ZIG="$(python3 -m ziglang version 2>/dev/null || zig version)"
  case "$ZIG" in 0.13.*|0.14.*) ;; *) ko "Zig $ZIG ne convient pas : pip install ziglang==0.14.1" ;; esac
fi
mkdir -p dist
ok "outils presents, version $VERSION"

echo "[2/4] Tests"
cargo test --release --quiet --workspace
ok "tests passes"

echo "[3/4] Linux"
if [ "$CIBLE" = windows ]; then
  echo "non demande"
else
  cargo build --release
  BIN="$SORTIE/release/$NOM"
  R="$(mktemp -d)"
  trap 'rm -rf "$R"' EXIT
  chmod 755 "$R"
  install -Dm755 "$BIN" "$R/usr/bin/$NOM"
  install -Dm644 "paquet/$NOM.desktop" "$R/usr/share/applications/$NOM.desktop"
  install -Dm644 assets/icone/calendrier.png "$R/usr/share/icons/hicolor/128x128/apps/$NOM.png"
  install -Dm644 assets/icone/calendrier.svg "$R/usr/share/icons/hicolor/scalable/apps/$NOM.svg"
  install -d "$R/usr/share/doc/$NOM"
  cat > "$R/usr/share/doc/$NOM/copyright" <<FIN
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: $NOM

Files: *
Copyright: 2026 Mickaël Picaud
License: GPL-3
 Texte complet : /usr/share/common-licenses/GPL-3
FIN
  chmod 644 "$R/usr/share/doc/$NOM/copyright"
  command -v dpkg-shlibdeps >/dev/null || ko "sudo apt install dpkg-dev"
  ARCH="$(dpkg --print-architecture)"   # amd64, ou arm64 sur une machine ARM
  # Dependances exactes, d'apres les bibliotheques reellement utilisees.
  mkdir -p "$R/debian" "$R/DEBIAN"
  printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$NOM" "$NOM" > "$R/debian/control"
  # -l : les bibliotheques du systeme passent avant d'eventuelles copies dans
  # /usr/local, qui n'appartiennent a aucun paquet.
  DEPS="$(cd "$R" && dpkg-shlibdeps -O -l"/usr/lib/$(gcc -print-multiarch)" "usr/bin/$NOM" 2>"$R/erreurs" \
    | sed -n 's/^shlibs:Depends=//p')" || { cat "$R/erreurs" >&2; ko "calcul des dependances (paquet dpkg-dev)"; }
  rm -r "$R/debian" "$R/erreurs"
  cat > "$R/DEBIAN/control" <<FIN
Package: $NOM
Version: $VERSION
Architecture: $ARCH
Maintainer: Mickael Picaud
Installed-Size: $(du -sk "$R/usr" | cut -f1)
Depends: $DEPS
Recommends: xdg-utils
Section: utils
Priority: optional
Description: Calendrier de travail poste
 Cycles d'equipes, jours feries, vacances scolaires, impression, exports PDF,
 Excel, HTML et agenda (.ics).
FIN
  dpkg-deb --root-owner-group --build "$R" "dist/${NOM}_${VERSION}_$ARCH.deb" >/dev/null
  ok "dist/${NOM}_${VERSION}_$ARCH.deb"
fi

echo "[4/4] Windows"
if [ "$CIBLE" = linux ]; then
  echo "non demande"
else
  cargo zigbuild --release --target "$WIN"
  cp "$SORTIE/$WIN/release/$NOM.exe" "dist/$NOM.exe"
  ok "dist/$NOM.exe"
  INSTALLATEUR="$PWD/dist/${NOM}_${VERSION}_installation.exe"
  makensis -V2 -DVERSION="$VERSION" -DEXE="$PWD/dist/$NOM.exe" -DSORTIE="$INSTALLATEUR" \
    paquet/installation.nsi
  ok "dist/${NOM}_${VERSION}_installation.exe"
fi
