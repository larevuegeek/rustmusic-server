# Déployer RustMusic Server

Le serveur est un seul binaire : il sert l'API (`/api`) et l'interface web, embarquée
à la compilation (`npm run build` dans `frontend/` avant `cargo build --release`).
Sans interface construite, le binaire répond aux appels d'API et renvoie vers Vite
(développement).

## Construire

```sh
karbon build
# → target/release/rustmusic-server(.exe)
```

Sans la CLI Karbon :

```sh
cd frontend && npm ci && npm run build
cd .. && cargo build --release -p rustmusic-server
```

## Développer

```sh
karbon dev
```

Compile et lance le serveur sur le port 3000 (recompilé à chaque enregistrement dans
`backend/src`) et Vite sur le port 5173 (rechargement à chaud). Tant que le serveur n'est
pas installé, l'assistant s'ouvre dans le navigateur, sur Vite. `npm run dev` à la racine
fait la même chose, sans la recompilation automatique.

## Réglages (variables d'environnement)

| Variable | Défaut | Rôle |
|---|---|---|
| `PORT` | `3000` | Port d'écoute (toutes les interfaces). |
| `DB_NAME` | `%APPDATA%\com.larevuegeek.rustmusic-server\rustmusic-server.db` (Windows), `~/.local/share/com.larevuegeek.rustmusic-server/…` (Linux) | La base. Son dossier reçoit aussi le secret du serveur, les pochettes, les avatars, les épisodes téléchargés, les sauvegardes (`backups/`) et les journaux (`logs/`). |
| `JWT_SECRET` | généré dans `server.secret` | Clé des sessions. La changer déconnecte tout le monde. |
| `APP_ENV` | `production` (binaire release) | `development` active les outils de débogage. |
| `TRUSTED_PROXIES` | vide | Adresses du reverse proxy dont on croit `X-Forwarded-For` (IP des sessions et de l'historique de connexion) et `X-Forwarded-Host` (contrôle d'origine du CSRF). |
| `LOG_FILE`, `LOG_FILE_LEVEL` | `logs/rustmusic_server.log`, `warn` | Journal sur disque. |
| `BODY_MAX_SIZE` | `10485760` | Taille maximale d'une requête (envois d'images, d'OPML…). |
| `PUID`, `PGID` | `1000` | Docker : utilisateur et groupe sous lesquels tourne le serveur (propriétaire de la musique sur le NAS). |
| `MDNS_ENABLED` | `true` | Annonce du serveur sur le réseau local (mDNS `_rustmusic._tcp`), pour que les applications RustMusic le trouvent seules. |

L'adresse publique du serveur (liens des emails) et l'envoi d'emails se règlent dans
l'interface : **Réglages › Envoi d'emails**. Podcasts et radios sont coupés par défaut :
**Réglages › Fonctions en ligne**.

## Docker (x86_64, ARM64)

Depuis le dossier du serveur :

```sh
docker build -f deploy/docker/Dockerfile -t rustmusic-server .
# Multi-architecture (NAS, Raspberry Pi) :
docker buildx build --platform linux/amd64,linux/arm64 -f deploy/docker/Dockerfile -t rustmusic-server .
```

Images publiées (amd64, arm64) : `ghcr.io/larevuegeek/rustmusic-server`, à chaque version
(`.github/workflows/docker.yml`). **NAS (Synology, Unraid, TrueNAS, QNAP, OpenMediaVault) :
voir [NAS.md](NAS.md)** : PUID/PGID, réseau hôte, carte son.

Exemple complet : [`deploy/docker/compose.yaml`](../deploy/docker/compose.yaml). Les données
vivent dans le volume `/data` ; la musique se monte où l'on veut (`/music`), puis se
déclare comme dossier d'une bibliothèque dans l'interface. Montée en lecture seule,
l'écriture des tags et le renommage échouent proprement : montez-la en `:rw` pour
les utiliser.

Au premier démarrage, le **code d'installation** s'affiche dans les journaux
(`docker logs rustmusic`) : il est demandé par l'assistant (`http://serveur:3000/install`).

Le multicast ne traverse pas le réseau « bridge » de Docker : DLNA, annonce aux
applications (mDNS), lecteurs réseau et carte son demandent le réseau de l'hôte,
prévu par [`compose.host.yaml`](../deploy/docker/compose.host.yaml). En bridge, on saisit
l'adresse du serveur dans l'application.

Le conteneur prend l'utilisateur `PUID`/`PGID` (1000 par défaut) et lui attribue `/data` ;
un healthcheck interroge `/api/server`.

## Service Linux (systemd)

[`deploy/systemd/rustmusic-server.service`](../deploy/systemd/rustmusic-server.service) :
utilisateur dédié, base dans `/var/lib/rustmusic`, système en lecture seule sauf ce
dossier. Si la musique est hors de `/home` et doit recevoir des tags, ajoutez son
chemin à `ReadWritePaths`.

## Service Windows

[`deploy/windows/install-service.ps1`](../deploy/windows/install-service.ps1), en
PowerShell administrateur : service `RustMusicServer` au démarrage, sous LocalService,
base dans `C:\ProgramData\RustMusic`. LocalService doit pouvoir lire les dossiers de
musique (Propriétés › Sécurité).

## HTTPS derrière un reverse proxy

Accès depuis l'extérieur pas à pas (Tailscale, Cloudflare Tunnel, Caddy, nginx, Traefik, ports à ne pas exposer) : [ACCES_EXTERIEUR.md](ACCES_EXTERIEUR.md).

Le serveur parle HTTP ; un reverse proxy (Caddy, nginx, Traefik…) termine TLS. Deux
règles :

1. Le proxy transmet **`X-Forwarded-Proto: https`** : les cookies de session et de
   CSRF reçoivent alors le drapeau `Secure`.
2. Le serveur n'est **joignable que par le proxy** (pare-feu, ou écoute sur un réseau
   Docker interne) : sinon un client pourrait prétendre venir en HTTPS.

Déclarez le proxy dans `TRUSTED_PROXIES` pour que l'IP réelle des clients apparaisse
dans **Réglages › Appareils** et dans l'historique de connexion.

Le streaming (morceaux, radios) est long : le proxy ne doit ni le mettre en tampon,
ni le couper au bout de 60 s.

**Caddy**

```caddy
musique.exemple.fr {
    reverse_proxy 127.0.0.1:3000 {
        flush_interval -1
    }
}
```

Caddy ajoute `X-Forwarded-Proto` de lui-même.

**nginx**

```nginx
server {
    listen 443 ssl http2;
    server_name musique.exemple.fr;
    # ssl_certificate … ; ssl_certificate_key … ;

    location / {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto https;
        proxy_buffering off;
        proxy_read_timeout 1h;
        client_max_body_size 20m;
    }
}
```

`Host` doit être conservé : la protection CSRF compare l'origine de la page à l'hôte.

## Mot de passe perdu

D'abord **Mot de passe oublié** sur la page de connexion : un lien part par email
(Réglages › Email). Sans envoi d'emails, ou sans accès à l'adresse, la ligne de
commande pose un mot de passe temporaire, à changer à la connexion suivante ; le
compte est débloqué et ses appareils déconnectés :

```sh
rustmusic-server reset-password            # liste les comptes
rustmusic-server reset-password david      # identifiant ou email
```

Elle écrit dans la base du serveur, qui peut tourner pendant ce temps : lancez-la
avec le même `DB_NAME` et le même utilisateur que lui.

- **Docker** : `docker exec -it --user 1000:1000 rustmusic rustmusic-server reset-password david`
  (`PUID:PGID` du conteneur).
- **Service Linux** : `sudo -u rustmusic env DB_NAME=/var/lib/rustmusic/rustmusic-server.db rustmusic-server reset-password david`.
- **Service Windows** : en PowerShell administrateur,
  `$env:DB_NAME="C:\ProgramData\RustMusic\rustmusic-server.db"; .\rustmusic-server.exe reset-password david`.

## Sauvegarder

**Réglages › Sauvegardes** prend une copie cohérente de la base à chaud (les dix plus
récentes sont gardées dans `backups/`), la télécharge ou la restaure. Une restauration
s'applique **au prochain redémarrage** ; la base remplacée reste à côté
(`rustmusic-server.db.before-restore`). Pour restaurer une sauvegarde venue
d'ailleurs, déposez le fichier `.db` dans `backups/`.

Les pochettes, avatars et épisodes téléchargés ne sont pas dans la base : ils se
recréent (scan, récupération des pochettes), ou se sauvegardent avec le dossier de
données entier.

## Applications mobiles (API Subsonic)

Le serveur répond à l'API Subsonic 1.16.1 (extensions OpenSubsonic) sous `/rest/` :
Symfonium, DSub, play:Sub, Substreamer, Feishin… Chaque profil crée son accès dans
**Réglages › Applications mobiles** (identifiant et mot de passe d'application,
révocable). Derrière un reverse proxy, `/rest/` doit être transmis comme le reste.

Quand une application limite le débit (`maxBitRate`, souvent en 4G), un fichier plus lourd
est envoyé en AAC à ce débit ; un fichier déjà plus léger part tel quel. `format=raw` envoie
toujours le fichier d'origine.

## Applications RustMusic (Desktop, mobile)

Les applications RustMusic parlent l'API du serveur (`/api/*`), la même que l'interface web.

**Trouver le serveur.** Sur le réseau local, le serveur s'annonce en mDNS comme service
`_rustmusic._tcp` (Bonjour, Avahi, `NsdManager` sur Android, `NWBrowser` sur iOS). Le TXT
porte `id` (identifiant stable), `name` (nom affiché) et `api` (version de l'API). Sans
mDNS (Docker en bridge, accès distant), on saisit l'adresse du serveur.

**Vérifier le serveur.** `GET /api/server` (sans session) répond
`{ product: "rustmusic-server", name, id, api, installed }`. L'`id` permet de reconnaître un
serveur déjà connu même si son adresse change. L'`api` ne change que lorsqu'une évolution
casse les clients existants.

**Se connecter.** L'application se déclare par deux en-têtes, sur chaque requête
d'authentification :

```http
X-RustMusic-Client: mobile          # ou desktop
X-RustMusic-Device: iPhone de David  # nom affiché dans « Appareils connectés »
```

- `POST /api/auth/login` `{ login, password }` → `data.session` :
  `{ token_type: "Bearer", access_token, expires_in, refresh_token, refresh_expires_in }`.
  Avec la double authentification, `data.two_factor` est vrai : on envoie le code avec
  `data.challenge` à `POST /api/auth/2fa/verify` `{ challenge, code }`, qui rend `data.session`.
- Chaque requête porte `Authorization: Bearer <access_token>` (15 min par défaut).
- Sur un 401, `POST /api/auth/refresh` `{ refresh_token }` rend une nouvelle paire. Le
  refresh token tourne à chaque renouvellement : l'ancien ne vaut plus rien.
- `POST /api/auth/logout` `{ refresh_token }` ferme la session de l'appareil.
- `data.session.session_id` désigne l'appareil : envoyé en `X-RustMusic-Session` sur
  `GET /api/auth/sessions`, il marque la session `current` dans la liste.

**Appairer sans rien taper.** Dans Réglages › Applications mobiles, « Connecter un appareil »
affiche un QR code (`rustmusic://pair?url=…&id=…&code=…`) et un code court (`ABCDE-FGHJK`),
valables 5 minutes, une seule fois. L'application envoie le code à
`POST /api/auth/pairing/claim` `{ code }` (avec ses en-têtes `X-RustMusic-*`) et reçoit sa
session comme à la connexion. Pour un téléphone, ouvrez la page avec l'adresse réseau du
serveur, pas `localhost` : c'est elle qui part dans le QR code.

**Profil.** L'en-tête `X-Profil-Id` choisit le profil d'écoute (le premier du compte sinon) ;
une adresse de flux accepte `?profil=<id>`.

**Hors ligne.** `GET /api/stream/{track_id}/download` envoie le fichier d'origine (taille,
reprise `Range`), ou de l'AAC avec `?format=aac&bitrate=128` pour économiser la place.

**Référence complète.** `/api/docs` (Swagger UI) et `/api/docs/openapi.json`, avec une
session : toutes les routes, et le détail de celles des applications.

L'application n'envoie pas de cookies : sans cookie, le contrôle CSRF ne s'applique pas.
Une requête qui vient d'un navigateur (en-têtes `Sec-Fetch-*`) n'est jamais traitée comme
une application : elle reçoit ses jetons en cookies HttpOnly, comme l'interface web. Une
application Tauri fait donc ses appels côté Rust (ou par le plugin HTTP), pas par le
`fetch` de sa webview.

**Écouter.** `GET /api/stream/{track_id}` (Bearer) accepte `Range` ; `max_rate`, `max_bits`
et `format` (`auto`, `flac`, `wav`, `original`) limitent le débit. Sur un réseau mobile,
`format=aac&bitrate=128` sert un flux AAC (avec perte, ADTS, `audio/aac`) de 32 à 320 kbit/s
(160 par défaut), 48 kHz et stéréo au plus : lu tel quel par les navigateurs, iOS et Android.
