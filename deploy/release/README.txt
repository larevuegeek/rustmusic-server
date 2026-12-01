RustMusic Server
================

Self-hosted audiophile music server: library, bit-perfect playback on the
server's sound card, lossless streaming to browsers and apps, DSD and SACD ISO,
DLNA server, UPnP/Sonos/AirPlay players, Subsonic-compatible API.
The web interface is embedded in the binary: nothing else to install.

Website: https://rustmusic.dev
Source and documentation: https://github.com/larevuegeek/rustmusic-server
License: GPL-3.0-only (see LICENSE)


Quick start
-----------

1. Run the server:
     Linux / macOS:  ./rustmusic-server
     Windows:        rustmusic-server.exe

2. On first start, an installation code is printed in the console and the
   install wizard opens in your browser (http://localhost:3000/install).
   Enter the code, create the admin account and your first library.

3. Other devices on the network: http://<server-address>:3000

Data (database, covers, backups, logs) lives in:
     Linux:    ~/.local/share/com.larevuegeek.rustmusic-server/
     macOS:    ~/Library/Application Support/com.larevuegeek.rustmusic-server/
     Windows:  %APPDATA%\com.larevuegeek.rustmusic-server\

Main settings (environment variables): PORT (3000), DB_NAME (database path,
its folder holds all data), TRUSTED_PROXIES (reverse proxy addresses),
MDNS_ENABLED (true). Full list: docs/DEPLOIEMENT.md in the repository.

Run as a service:
     Linux:    rustmusic-server.service (systemd unit, instructions inside)
     Windows:  install-service.ps1 (PowerShell as administrator)

macOS: the binary is not signed. If it is blocked, run once:
     xattr -d com.apple.quarantine ./rustmusic-server

Docker / NAS (Synology, Unraid, TrueNAS, QNAP...): use the image
ghcr.io/larevuegeek/rustmusic-server, see docs/NAS.md.

Never expose ports 8200 (DLNA, no authentication), 8201, 1900 or 5353 to the
Internet. Remote access: docs/ACCES_EXTERIEUR.md.


Démarrage rapide (français)
---------------------------

1. Lancez le serveur : ./rustmusic-server (Linux, macOS) ou rustmusic-server.exe
   (Windows).
2. Au premier démarrage, le code d'installation s'affiche dans la console et
   l'assistant s'ouvre dans le navigateur (http://localhost:3000/install) :
   saisissez le code, créez le compte administrateur et la première bibliothèque.
3. Depuis les autres appareils du réseau : http://<adresse-du-serveur>:3000

Données, variables d'environnement et services : voir plus haut, ou
docs/DEPLOIEMENT.md dans le dépôt. NAS et Docker : docs/NAS.md. Accès depuis
l'extérieur : docs/ACCES_EXTERIEUR.md.
