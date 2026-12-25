# <img src="assets/icone/calendrier.svg" width="40" align="center" alt=""> Calendrier Automatique

[![GitHub release](https://img.shields.io/github/release/Micka41/calendrier-automatique.svg)](https://github.com/Micka41/calendrier-automatique/releases)
[![Téléchargements](https://img.shields.io/github/downloads/Micka41/calendrier-automatique/total.svg?label=t%C3%A9l%C3%A9chargements)](https://github.com/Micka41/calendrier-automatique/releases)
[![Maintenance](https://img.shields.io/maintenance/yes/2027.svg)](https://github.com/Micka41/calendrier-automatique)
[![GitHub license](https://img.shields.io/github/license/Micka41/calendrier-automatique.svg)](https://github.com/Micka41/calendrier-automatique/blob/main/LICENSE)
[![GitHub issues](https://img.shields.io/github/issues/Micka41/calendrier-automatique.svg)](https://github.com/Micka41/calendrier-automatique/issues)
[![GitHub stars](https://img.shields.io/github/stars/Micka41/calendrier-automatique.svg)](https://github.com/Micka41/calendrier-automatique/stargazers)
[![Construire](https://github.com/Micka41/calendrier-automatique/actions/workflows/construire.yml/badge.svg)](https://github.com/Micka41/calendrier-automatique/actions/workflows/construire.yml)

[<img alt="Buy Me A Coffee" src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" height="40">](https://www.buymeacoffee.com/micka41 "Buy Me A Coffee") [<img style="background:#ccc;border-radius:10px" alt="PayPal" src="https://www.paypalobjects.com/paypal-ui/logos/svg/paypal-color.svg" width="200" height="40px" />](https://paypal.me/mpicaud41)

Calendrier de travail posté pour Linux, Windows et Android, d'après les versions Delphi (5.33) et C#.

L'interface utilise les contrôles du système grâce à wxWidgets (bibliothèque wxDragon) : GTK 3
sous Linux, Win32 sous Windows. Elle suit donc le thème, les polices et les dialogues du bureau.

## Installer

- **Linux** (Mint 22, Ubuntu 24.04, Debian 13 ou plus récent) :
  `sudo apt install ./calendrier-auto_*_amd64.deb`. Sur un ordinateur ARM 64 bits (Raspberry Pi…),
  prendre le fichier `_arm64.deb`.
- **Windows 10/11 64 bits** : `calendrier-auto_*_installation.exe` installe l'application pour
  l'utilisateur, sans droits d'administrateur. `calendrier-auto.exe` se lance directement, sans
  installation. Ces fichiers conviennent aussi aux PC ARM sous Windows 11, qui savent les exécuter.
- **Android 10 ou plus récent** (64 bits) : ouvrir `calendrier-auto_*.apk` et autoriser
  l'installation depuis cette source.

## Ligne de commande

```bash
calendrier-auto liste
calendrier-auto export -e "Kimberly-Clark" -q "Equipe A" -a 2027 -z "Zone B" planning.pdf
calendrier-auto export --portrait planning.xlsx     # ou .html
```

Sans options, l'export reprend les derniers choix faits dans l'application.

## Agenda (Google, Outlook, Nextcloud…)

*Fichier > Exporter vers un agenda (.ics)* crée un événement « journée entière » par jour de
l'année affichée. Importez-le dans un agenda créé pour lui : il sera facile à vider.

Pour un agenda qui suit les changements, déposez le fichier sur un serveur web avec un cron, puis
abonnez l'agenda à son adresse. Sans `-a`, le fichier contient l'année en cours et la suivante :

```bash
calendrier-auto export -e "Pyrex" -q "Equipe E" /var/www/html/planning.ics
```

## Android

L'application affiche le mois ou l'année, modifie des jours (appui long puis glissement pour en
choisir plusieurs), importe les `.cal` faits sur ordinateur et peut tenir à jour un agenda du
téléphone, que Google synchronise ensuite. Dans cet agenda, elle ne touche qu'aux événements dont
la description est « Ajouté par Calendrier Automatique ».

Les jours modifiés ne sont pas partagés entre le téléphone et l'ordinateur.

## Construire

```bash
sudo apt install cmake ninja-build g++ libclang-dev pkg-config libgtk-3-dev libpng-dev \
  libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev dpkg-dev
./construire.sh linux      # tests, puis dist/*.deb
```

La première compilation télécharge et compile wxWidgets, ce qui est long ; les suivantes sont
rapides.

Pour Windows depuis Linux, il faut en plus :

```bash
sudo apt install gcc-mingw-w64-x86-64 nsis
rustup target add x86_64-pc-windows-gnu
python3 -m venv ~/.zig && . ~/.zig/bin/activate
pip install cargo-zigbuild ziglang==0.14.1   # Zig 0.15 et suivants ne conviennent pas
./construire.sh windows
```

Depuis Windows, avec Visual Studio Build Tools, CMake et Ninja : `cargo build --release`.

### Android

`./android/construire.sh` n'utilise que le SDK Android 36, le NDK et `kotlinc`, sans Gradle ni
bibliothèque. L'interface (`android/src/`) est en Kotlin ; les calculs et les fichiers sont ceux de
l'application de bureau, par l'intermédiaire de `android/coeur/`.

Android n'accepte une mise à jour que si elle porte la même signature. À faire une seule fois,
après avoir créé le dépôt GitHub : `./android/cle.sh` crée la clé et la confie à GitHub, ou
indique quoi coller sur le site si `gh` n'est pas installé. Sans elle,
on obtient un APK d'essai, qui n'est pas publié.

### Avec GitHub

`.github/workflows/construire.yml` compile les trois versions à chaque envoi sur `main` ; les
fichiers sont dans l'onglet *Actions*. Pour publier une version, il suffit de pousser un tag : il
donne son numéro à l'application et crée la release avec les `.deb`, l'`.exe` et l'APK signé.

```bash
git tag 2026.12.8 && git push origin 2026.12.8
```

Au démarrage, l'application compare son numéro à celui de la dernière release de
[Micka41/calendrier-automatique](https://github.com/Micka41/calendrier-automatique) (adresse dans
`src/maj.rs`). Le dépôt doit être public. *Aide > Vérifier au démarrage* désactive cette recherche.

## Version

`année.mois.itération` : 2026.12.1, puis 2026.12.2, puis 2027.1.1. Le mois s'écrit sans zéro
devant, Cargo le refuse. Sur GitHub, le numéro vient du tag. Celui de `Cargo.toml` ne sert qu'aux
compilations faites sans tag.

## Données

| Système | Dossier |
|---|---|
| Linux | `~/.local/share/calendrier-auto/` |
| Windows | `%APPDATA%\mpicaud\calendrier-auto\data\` |

- `Entreprises/*.cal` : format XML de la version C#, relisible par elle. L'import accepte aussi
  les `.cal` Delphi.
- `perso.json` : jours modifiés à la main, par entreprise et équipe.
- `reglages.json` : derniers choix.
- `vacances *.json` : cache des vacances scolaires, actualisé au bout de 30 jours.
- `Pays/*.conf` (facultatif) : fériés et vacances d'autres pays, même format que
  `assets/pays/*.conf`. Un fichier qui porte le nom d'un pays fourni le remplace.

La variable `CALENDRIER_AUTO_DOSSIER` permet d'utiliser un autre dossier.

## Code

| Fichier | Rôle |
|---|---|
| `src/modele.rs`, `src/calxml.rs` | Entreprise, équipe, poste, cycle ; fichiers `.cal` |
| `src/feries.rs`, `src/vacances.rs` | Fériés (Pâques, etc.), vacances en ligne et embarquées |
| `src/etat.rs`, `src/stockage.rs` | État de l'application, fichiers de l'utilisateur |
| `src/export/` | PDF, Excel, HTML, agenda |
| `src/edition.rs` | Modèle de l'éditeur d'entreprise, sans interface |
| `src/ui/mod.rs` | Fenêtre principale |
| `src/ui/dessin.rs` | Dessin du calendrier, à l'écran et sur papier |
| `src/ui/editeur.rs` | Boîte de dialogue de l'éditeur |
| `src/cli.rs` | Ligne de commande |
| `android/` | Application Android |
| `assets/icone/` | Icône : `calendrier.svg`, et `generer.sh` pour les autres formats |
| `tests/metier.rs` | Tests, dont la comparaison avec l'algorithme C# |

## Licence

© 2026 Mickaël Picaud. Logiciel libre sous [GNU GPL version 3](LICENSE), fourni sans aucune
garantie : chacun peut l'utiliser, le modifier et le redistribuer, à condition de donner le code
source sous la même licence.

L'exécutable contient [wxWidgets](https://www.wxwidgets.org) (wxWindows Library Licence) et des
bibliothèques Rust sous licences permissives, listées dans `Cargo.lock`. Vacances scolaires :
ministère de l'Éducation nationale, Licence Ouverte 2.0.
