# Accéder au serveur depuis l'extérieur

Sur le réseau local, tout fonctionne tout seul : `http://<serveur>:3000`, et les applications
trouvent le serveur par mDNS. Pour écouter sa musique en 4G, au bureau ou chez des amis, il
faut une porte d'entrée depuis Internet. Trois façons de faire, de la plus simple à la plus
exposée :

| Méthode | Ports à ouvrir sur la box | HTTPS | Pour qui |
|---|---|---|---|
| [Tailscale](#1-tailscale-recommandé) | aucun | oui (`tailscale serve`) | **la plupart des gens** : soi-même, sa famille, ses appareils |
| [Cloudflare Tunnel](#2-cloudflare-tunnel) | aucun | oui (Cloudflare) | une adresse publique sans ouvrir de port, usage modéré |
| [Reverse proxy + redirection de port](#3-reverse-proxy-https-et-redirection-de-port) | 443 (et 80) | oui (Let's Encrypt) | adresse publique, contrôle total, on sait ce qu'on fait |

Dans tous les cas : **n'ouvrez jamais le port 3000 directement sur Internet.** Le serveur
parle HTTP en clair ; mots de passe et jetons de session passeraient lisibles.

---

## Ce qu'il faut savoir avant de commencer

### Les réglages du serveur concernés

Ce sont des variables d'environnement (voir [DEPLOIEMENT.md](DEPLOIEMENT.md#réglages-variables-denvironnement)) :

| Variable | Défaut | À quoi elle sert ici |
|---|---|---|
| `PORT` | `3000` | Port HTTP du serveur, celui vers lequel le proxy ou le tunnel pointe. |
| `TRUSTED_PROXIES` | vide | Adresses (IP ou plages CIDR, séparées par des virgules) du proxy ou du tunnel. Seules ces adresses peuvent faire croire au serveur `X-Forwarded-For` (vraie IP du client dans **Réglages › Appareils** et l'historique des connexions, limitation de débit) et `X-Forwarded-Host` (contrôle d'origine du CSRF). |
| `HOST` | `0.0.0.0` | Adresse d'écoute. `127.0.0.1` quand le proxy tourne **sur la même machine, hors Docker** : le serveur n'est alors plus joignable que par lui. Attention, les applications du réseau local ne le joignent plus non plus. |
| `BODY_MAX_SIZE` | `10485760` (10 Mo) | Taille maximale d'un envoi (pochettes, OPML, M3U, import de réglages). La limite du proxy doit être au moins égale. |
| `RATE_LIMIT_MAX`, `RATE_LIMIT_WINDOW` | `0` (coupé), `60` | Limitation de débit par IP (requêtes par fenêtre de N secondes). Si vous l'activez, soyez large : une grille d'albums charge des dizaines de pochettes d'un coup. |

Valeurs typiques de `TRUSTED_PROXIES` :

- proxy ou tunnel sur la même machine, serveur hors Docker ou en réseau hôte : `127.0.0.1,::1` ;
- proxy dans un conteneur Docker, ou serveur en réseau « bridge » : `172.16.0.0/12` (plages
  Docker par défaut) ;
- `*` fait confiance à tout le monde : seulement si le port 3000 n'est joignable **que** par le proxy.

### Ce qu'un proxy doit faire pour RustMusic

1. **Terminer le HTTPS** et transmettre `X-Forwarded-Proto: https` : les cookies de session
   et de CSRF reçoivent alors le drapeau `Secure`.
2. **Garder l'en-tête `Host`** d'origine (ou envoyer `X-Forwarded-Host` depuis une adresse
   de `TRUSTED_PROXIES`). La protection CSRF compare l'origine de la page à cet hôte : sans
   lui, chaque action de l'interface web échoue en `403 Cross-site request rejected`.
3. **Ne pas mettre les réponses en tampon.** Les flux audio (`/api/stream/…`, `/rest/stream`,
   radios relayées) et l'état en direct du lecteur local (`/api/local/events`, en
   Server-Sent Events) doivent passer au fil de l'eau.
4. **Ne pas couper les connexions longues.** Un morceau de 20 minutes, une radio écoutée une
   soirée, un flux SSE ouvert tant que la page est affichée : le délai de lecture du proxy
   doit se compter en heures, pas en secondes.
5. **Laisser passer les en-têtes `Range`** (reprise, avance rapide, téléchargement hors ligne)
   et transmettre `/rest/` (API Subsonic) comme le reste.

Le serveur n'utilise pas de WebSocket : aucune configuration `Upgrade` n'est nécessaire.

---

## 1. Tailscale (recommandé)

[Tailscale](https://tailscale.com) relie vos appareils par un réseau privé chiffré
(WireGuard). Rien n'est ouvert sur Internet : seuls les appareils connectés à **votre**
compte voient le serveur. Gratuit pour un usage personnel. Si votre box est derrière un
CGNAT (IP partagée, fréquent en 4G/5G box et chez certains opérateurs fibre), c'est aussi la
solution qui marche sans rien demander à l'opérateur.

### Installer

Sur la machine du serveur :

- **Linux, Raspberry Pi** : `curl -fsSL https://tailscale.com/install.sh | sh` puis `sudo tailscale up` ;
- **Synology** : Centre de paquets › *Tailscale* ;
- **Unraid** : plugin *Tailscale* (Community Applications) ;
- **TrueNAS SCALE** : Apps › *Tailscale* ;
- **Windows, macOS** : l'application de [tailscale.com/download](https://tailscale.com/download).

Puis l'application Tailscale sur le téléphone et l'ordinateur, connectée au même compte.

Installez Tailscale **sur l'hôte** (le NAS), pas dans le conteneur RustMusic : le serveur
garde son réseau (hôte ou bridge) et ses fonctions locales (DLNA, mDNS).

### Accéder en HTTP (le plus simple)

Avec **MagicDNS** (activé par défaut), le serveur est joignable à `http://<nom-machine>:3000`
depuis tout appareil du tailnet, en 4G compris. Le trafic est chiffré par WireGuard même
en HTTP.

### Accéder en HTTPS avec `tailscale serve` (conseillé)

Une vraie adresse HTTPS, avec certificat valide, est préférable : certaines fonctions des
navigateurs ne marchent qu'en « contexte sécurisé », et les cookies sont marqués `Secure`.

1. Console d'administration Tailscale › **DNS** : activez MagicDNS et **HTTPS Certificates**.
2. Sur le serveur :

   ```sh
   sudo tailscale serve --bg 3000
   tailscale serve status
   # → https://nas.tailnet-1234.ts.net proxied to http://127.0.0.1:3000
   ```

3. Déclarez le proxy au serveur : `TRUSTED_PROXIES=127.0.0.1,::1` (serveur hors Docker ou en
   réseau hôte), ou `172.16.0.0/12` si le conteneur est en bridge (les connexions arrivent
   alors de la passerelle Docker).

L'interface est à `https://nas.tailnet-1234.ts.net`. Pour arrêter : `sudo tailscale serve reset`.

`tailscale serve` ne met en tampon ni les flux ni le SSE, et n'impose pas de délai : rien
d'autre à régler.

> `tailscale funnel` publierait cette adresse sur **tout Internet**. C'est alors un accès
> public comme les sections suivantes : mêmes précautions (mots de passe forts, 2FA).

### Limites

- Chaque appareil doit avoir Tailscale actif (le VPN de l'application sur le téléphone).
- Pour un proche, partagez la machine (*Share* dans la console) ou invitez-le dans le tailnet.
- Les clients Subsonic marchent tels quels, avec l'adresse Tailscale.

---

## 2. Cloudflare Tunnel

`cloudflared` ouvre une connexion **sortante** vers Cloudflare, qui publie votre serveur sur
un nom de domaine en HTTPS. Aucun port ouvert sur la box, CGNAT compris. Il faut un nom de
domaine géré par Cloudflare (plan gratuit suffisant).

### Mettre en place (tunnel géré depuis le tableau de bord)

1. Cloudflare › **Zero Trust** › Networks › **Tunnels** › *Create a tunnel* › Cloudflared.
   Copiez le jeton.
2. *Public Hostname* : `musique.exemple.fr` → type **HTTP** → URL `rustmusic:3000` (même
   réseau Docker que le conteneur ci-dessous) ou `localhost:3000` (serveur en réseau hôte,
   `cloudflared` aussi).
3. À côté de RustMusic, dans le même `compose.yaml` :

   ```yaml
   services:
     rustmusic:
       # … (voir deploy/docker/compose.yaml)
       environment:
         TRUSTED_PROXIES: 172.16.0.0/12   # le conteneur cloudflared
       # plus besoin de publier le port 3000 sur Internet ; gardez-le pour le réseau local

     cloudflared:
       image: cloudflare/cloudflared:latest
       container_name: cloudflared
       restart: unless-stopped
       command: tunnel --no-autoupdate run
       environment:
         TUNNEL_TOKEN: ${TUNNEL_TOKEN}     # dans un fichier .env à côté, jamais commité
   ```

   Avec le serveur en réseau hôte (`compose.host.yaml`), mettez aussi `cloudflared` en
   `network_mode: host`, pointez le tunnel sur `localhost:3000` et utilisez
   `TRUSTED_PROXIES=127.0.0.1,::1`.

Sans Docker, en fichier de configuration (`/etc/cloudflared/config.yml`) :

```yaml
tunnel: 6ff42ae2-765d-4adf-8112-31c55c1551ef
credentials-file: /etc/cloudflared/6ff42ae2-765d-4adf-8112-31c55c1551ef.json
ingress:
  - hostname: musique.exemple.fr
    service: http://localhost:3000
  - service: http_status:404
```

Cloudflare garde l'en-tête `Host` et ajoute `X-Forwarded-Proto: https` et `X-Forwarded-For` :
la protection CSRF et les cookies `Secure` fonctionnent sans autre réglage.

### À savoir avant de choisir Cloudflare

- **Conditions d'utilisation.** Les conditions de Cloudflare (*Service-Specific Terms*,
  partie CDN) réservent la diffusion de vidéo et d'une part disproportionnée de fichiers
  volumineux, audio compris, à leurs offres payantes dédiées. Écouter seul sa bibliothèque
  passe en général inaperçu ; du FLAC 24/192 en continu pour plusieurs utilisateurs, c'est
  exactement l'usage visé, avec un risque de bridage ou de suspension du compte. Lisez les
  conditions en vigueur, et préférez Tailscale ou un reverse proxy pour un usage intensif.
- **100 Mo par requête** au plus en envoi (plans Free et Pro). Les envois de RustMusic sont
  bien en dessous (`BODY_MAX_SIZE`, 10 Mo par défaut) ; ne le montez pas au-delà.
- **100 secondes** pour que le serveur commence à répondre, sinon erreur 524. Les flux, qui
  commencent tout de suite, ne sont pas concernés ; une opération d'administration très
  longue peut l'être.
- Cloudflare **déchiffre** le trafic à sa périphérie : il voit ce qui passe.
- **Cloudflare Access** (page de connexion Zero Trust devant le site) bloque les
  applications RustMusic et les clients Subsonic, qui ne savent pas passer cette page.
  Ne le mettez pas devant `/api` et `/rest`.

---

## 3. Reverse proxy HTTPS et redirection de port

Un reverse proxy reçoit les connexions HTTPS sur le port 443, obtient seul son certificat
Let's Encrypt et transmet au serveur en HTTP sur le réseau local.

### Prérequis

1. **Un nom de domaine** pointant vers votre IP publique : un domaine à vous (enregistrement
   `A`/`AAAA`), ou un DNS dynamique si l'IP change (DuckDNS, le DDNS de la box, `synology.me`…).
2. **Une IP publique joignable** : pas de CGNAT. Si la box ne peut pas rediriger de port,
   passez par Tailscale ou Cloudflare Tunnel.
3. **Redirection de port sur la box** : `443/tcp` (et `80/tcp`, pour l'obtention et le
   renouvellement du certificat et la redirection vers HTTPS) vers la machine **du proxy**.
   Rien d'autre (voir [ce qu'il ne faut jamais exposer](#ce-quil-ne-faut-jamais-exposer)).

### Caddy (le plus simple)

Certificat Let's Encrypt automatique, HTTPS et redirection HTTP → HTTPS par défaut, `Host`
gardé, `X-Forwarded-For/Proto/Host` ajoutés, pas de délai de lecture sur les réponses.

`Caddyfile`, Caddy installé sur la machine du serveur :

```caddy
musique.exemple.fr {
    # Les envois (pochettes, imports) : au moins BODY_MAX_SIZE
    request_body {
        max_size 20MB
    }

    reverse_proxy 127.0.0.1:3000 {
        # Flux audio et SSE envoyés au fil de l'eau
        flush_interval -1
    }
}
```

Côté serveur : `TRUSTED_PROXIES=127.0.0.1,::1`, et `HOST=127.0.0.1` si vous voulez que seul
Caddy puisse le joindre (hors Docker, et sans applications à joindre sur le réseau local).

Caddy en Docker, sur le même réseau que RustMusic (installation « bridge ») :

```yaml
services:
  caddy:
    image: caddy:2
    restart: unless-stopped
    ports:
      - "80:80"
      - "443:443"
      - "443:443/udp"   # HTTP/3
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - ./caddy-data:/data
      - ./caddy-config:/config
```

avec `reverse_proxy rustmusic:3000` dans le Caddyfile et `TRUSTED_PROXIES=172.16.0.0/12`
côté RustMusic. Si RustMusic est en réseau hôte, mettez Caddy en `network_mode: host` aussi
et gardez `127.0.0.1:3000`.

### Nginx

Certificat avec certbot (`sudo certbot --nginx -d musique.exemple.fr`), puis :

```nginx
server {
    listen 80;
    server_name musique.exemple.fr;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl;
    http2 on;
    server_name musique.exemple.fr;

    ssl_certificate     /etc/letsencrypt/live/musique.exemple.fr/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/musique.exemple.fr/privkey.pem;

    # Envois (pochettes, OPML, M3U, imports) : au moins BODY_MAX_SIZE
    client_max_body_size 20m;

    location / {
        proxy_pass http://127.0.0.1:3000;
        proxy_http_version 1.1;
        proxy_set_header Connection "";

        # Hôte public : contrôle CSRF, cookies Secure, vraie IP
        proxy_set_header Host              $host;
        proxy_set_header X-Forwarded-Host  $host;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-For   $proxy_add_x_forwarded_for;
        proxy_set_header X-Real-IP         $remote_addr;

        # Flux audio et SSE (/api/local/events) : pas de tampon, pas de coupure
        proxy_buffering         off;
        proxy_cache             off;
        proxy_request_buffering off;
        proxy_read_timeout      1h;
        proxy_send_timeout      1h;
    }
}
```

Nginx transmet `Range` par défaut. Côté serveur : `TRUSTED_PROXIES=127.0.0.1,::1` (ou la
plage Docker si nginx est en conteneur).

### Traefik (labels Docker)

Configuration statique de Traefik (`traefik.yml`), une fois pour toutes :

```yaml
entryPoints:
  web:
    address: ":80"
    http:
      redirections:
        entryPoint: { to: websecure, scheme: https }
  websecure:
    address: ":443"
    transport:
      respondingTimeouts:
        # Traefik v3 coupe la lecture d'une requête au bout de 60 s par défaut :
        # sans effet sur l'écoute, à relever seulement pour de gros envois lents.
        readTimeout: 300s

certificatesResolvers:
  letsencrypt:
    acme:
      email: vous@exemple.fr
      storage: /letsencrypt/acme.json
      httpChallenge: { entryPoint: web }

providers:
  docker:
    exposedByDefault: false
    network: proxy
```

Et sur le service RustMusic (installation « bridge », réseau Docker `proxy` partagé avec
Traefik) :

```yaml
services:
  rustmusic:
    image: ghcr.io/larevuegeek/rustmusic-server:latest
    # … volumes, PUID/PGID (voir deploy/docker/compose.yaml)
    environment:
      TRUSTED_PROXIES: 172.16.0.0/12
    networks: [proxy]
    labels:
      - traefik.enable=true
      - traefik.http.routers.rustmusic.rule=Host(`musique.exemple.fr`)
      - traefik.http.routers.rustmusic.entrypoints=websecure
      - traefik.http.routers.rustmusic.tls.certresolver=letsencrypt
      - traefik.http.services.rustmusic.loadbalancer.server.port=3000

networks:
  proxy:
    external: true
```

Traefik garde `Host`, ajoute les `X-Forwarded-*`, ne met pas les réponses en tampon (le SSE
est transmis immédiatement) et n'impose pas de délai d'écriture : rien d'autre à régler.

Avec `compose.host.yaml` (réseau hôte), Traefik ne peut pas joindre le conteneur par son
réseau Docker : déclarez le service dans un fichier du *file provider*
(`url: http://<ip-du-nas>:3000`), ou préférez Caddy.

### Le reverse proxy de Synology DSM

DSM 7.2 : Panneau de configuration › Portail de connexion › Avancé › **Proxy inversé** ›
Créer :

- source : HTTPS, `musique.exemple.fr`, port 443 ; destination : HTTP, `localhost`, port 3000 ;
- **Paramètres avancés** : délais de connexion, d'envoi et de lecture du proxy à `3600`
  secondes (60 par défaut : la lecture serait coupée au bout d'une minute) ;
- certificat : Sécurité › Certificat › Ajouter (Let's Encrypt), puis l'associer au nom ;
- côté RustMusic (réseau hôte) : `TRUSTED_PROXIES=127.0.0.1,::1`.

---

## Ce qu'il ne faut jamais exposer

Le serveur ouvre d'autres ports pour le réseau local. **Aucun** ne doit être redirigé depuis
la box, ni ouvert par une règle de pare-feu vers Internet :

| Port | Rôle | Pourquoi pas sur Internet |
|---|---|---|
| `3000/tcp` | interface, API, Subsonic | HTTP en clair : seulement derrière le proxy HTTPS ou un tunnel |
| `8200/tcp` | serveur DLNA | **aucune authentification** : toute la bibliothèque lisible par n'importe qui |
| `8201/tcp` | flux vers les lecteurs réseau (UPnP, Sonos…) | prévu pour les appareils du réseau local |
| `1900/udp` | SSDP (découverte DLNA/UPnP) | protocole de réseau local, utilisé pour des attaques par amplification |
| `5353/udp` | mDNS (annonce aux applications) | lien local par nature ; `MDNS_ENABLED=false` le coupe |

Désactivez aussi l'**UPnP IGD** de la box (ouverture automatique de ports par les appareils)
si vous ne vous en servez pas, et sur IPv6 vérifiez que le pare-feu de la box bloque bien
les connexions entrantes vers le serveur.

---

## Sécurité : ce qui est déjà en place, ce qu'il reste à faire

Déjà dans le serveur :

- **Verrouillage après échecs** : 5 mots de passe faux de suite verrouillent le compte
  15 minutes. Chaque tentative est notée dans l'historique des connexions
  (**Réglages › Appareils**), avec l'IP réelle si `TRUSTED_PROXIES` est bien réglé.
- **Double authentification (TOTP)** dans **Réglages › Compte** : activez-la pour chaque
  compte accessible depuis Internet, administrateurs en premier.
- **Sessions par appareil** : chaque navigateur ou application a la sienne, visible et
  révocable dans **Réglages › Appareils**. Jetons d'accès courts (15 min), renouvelés.
- **Mots de passe d'application Subsonic** distincts du mot de passe du compte, révocables
  un par un (**Réglages › Applications mobiles**). La 2FA ne s'applique pas à eux : ne
  réutilisez pas le mot de passe du compte.
- **Protection CSRF** (contrôle d'origine et jeton), cookies de session `HttpOnly` et
  `SameSite=Lax`, marqués `Secure` derrière HTTPS.

À faire de votre côté :

- des mots de passe longs et uniques ; supprimez les comptes inutilisés ;
- éventuellement une limitation de débit : `RATE_LIMIT_MAX` côté serveur (large), ou au niveau
  du proxy sur `/api/auth/` (`limit_req` de nginx, plugin `rate_limit` de Caddy, middleware
  `ratelimit` de Traefik), ou fail2ban sur les journaux du proxy ;
- tenir à jour le serveur, le proxy et le NAS ;
- **des sauvegardes** : **Réglages › Sauvegardes** (copie de la base à chaud), et le dossier
  de données entier de temps en temps, sur un autre disque. Une exposition à Internet est
  justement le moment où l'on est content d'en avoir une.

---

## Applications RustMusic et clients Subsonic

### L'adresse publique

Une fois l'accès extérieur en place, l'adresse du serveur pour tout le monde est celle du
proxy ou du tunnel : `https://musique.exemple.fr` ou `https://nas.tailnet-1234.ts.net`
(sans `:3000`, sans `/api`).

Renseignez-la aussi dans **Réglages › Envoi d'emails** (adresse publique du serveur) : c'est
elle que portent les liens des emails (invitation, mot de passe oublié).

### Appairer une application par QR code

**Réglages › Applications mobiles › Connecter un appareil** affiche un QR code
`rustmusic://pair?url=…&id=…&code=…` et un code court `ABCDE-FGHJK`, valables 5 minutes et
une seule fois.

L'adresse mise dans le QR code (`url=`) est **celle de la page ouverte dans le navigateur** :
l'interface envoie au serveur sa propre origine (`window.location.origin`). Donc :

- pour qu'un téléphone puisse joindre le serveur de partout, **ouvrez l'interface par
  l'adresse publique** (`https://musique.exemple.fr`) avant de cliquer sur « Connecter un
  appareil » ;
- ouverte par `http://192.168.1.10:3000`, le QR code porte l'adresse locale : l'application
  ne marchera qu'à la maison ;
- ouverte par `localhost`, l'interface affiche un avertissement : cette adresse ne mène nulle
  part depuis un téléphone.

L'`id` du QR code est l'identifiant stable du serveur (`GET /api/server`) : l'application
reconnaît le même serveur même si son adresse change.

Sur l'application Desktop, saisissez l'adresse publique, puis le code court.

### Clients Subsonic (Symfonium, DSub, play:Sub, Substreamer, Feishin…)

- Serveur : `https://musique.exemple.fr` (le client ajoute `/rest/` lui-même).
- Identifiant et mot de passe : ceux créés dans **Réglages › Applications mobiles**, pas
  ceux du compte.
- En 4G, réglez un débit maximal dans le client : un fichier plus lourd est alors envoyé en
  AAC à ce débit (voir [DEPLOIEMENT.md](DEPLOIEMENT.md#applications-mobiles-api-subsonic)).

---

## Vérifier

Depuis un appareil **hors** du réseau local (téléphone en 4G, Wi-Fi coupé) :

```sh
curl -s https://musique.exemple.fr/api/server
# → {"valid":true,"data":{"product":"rustmusic-server","name":…,"id":…,"api":…,"installed":true},…}
```

Puis, dans le navigateur : se connecter, enregistrer un réglage (vérifie le CSRF), lancer un
morceau long et avancer à la fin (vérifie `Range` et l'absence de coupure), et contrôler dans
**Réglages › Appareils** que l'IP affichée est celle du téléphone, pas celle du proxy.

## Dépannage

| Symptôme | Cause probable |
|---|---|
| Connexion possible mais chaque action échoue en 403 (`Cross-site request rejected`) | Le proxy réécrit `Host` : gardez-le, ou envoyez `X-Forwarded-Host` et déclarez le proxy dans `TRUSTED_PROXIES`. |
| La lecture s'arrête au bout de 60 s (ou 100 s) | Délai de lecture du proxy trop court (`proxy_read_timeout` nginx, réglages DSM), ou limite de Cloudflare. |
| L'état du lecteur local ne se met à jour que par à-coups | Le proxy met le SSE (`/api/local/events`) en tampon : `proxy_buffering off`, `flush_interval -1`. |
| Envoi de pochette ou d'import refusé (413) | Limite du proxy (`client_max_body_size`, `request_body`) plus basse que `BODY_MAX_SIZE`. |
| **Réglages › Appareils** montre l'IP du proxy pour tout le monde | `TRUSTED_PROXIES` vide ou ne contient pas l'adresse vue par le serveur (en Docker bridge : la plage Docker, pas `127.0.0.1`). |
| Le QR code mène à une adresse locale | L'interface était ouverte par l'adresse locale : rouvrez-la par l'adresse publique et générez un nouveau code. |
| Rien ne répond de l'extérieur, tout marche à la maison | CGNAT (l'IP WAN de la box n'est pas l'IP publique vue par un site comme ifconfig.me), redirection de port absente, ou pare-feu du NAS : passez par Tailscale ou Cloudflare Tunnel. |
