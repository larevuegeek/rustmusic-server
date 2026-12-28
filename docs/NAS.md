# RustMusic Server sur un NAS

Image : `ghcr.io/larevuegeek/rustmusic-server` (amd64 et arm64 ; les NAS ARM 32 bits ne
sont pas pris en charge). Deux modèles de déploiement :

| Fichier | Réseau | Pour |
|---|---|---|
| [`compose.yaml`](../deploy/docker/compose.yaml) | bridge, port 3000 | l'interface web et les applications, adresse saisie à la main |
| [`compose.host.yaml`](../deploy/docker/compose.host.yaml) | réseau de l'hôte | tout : DLNA, applications qui trouvent le serveur seules (mDNS), lecteurs réseau (UPnP, AirPlay, Sonos), carte son ou DAC USB du NAS |

## Les trois règles, quel que soit le NAS

1. **PUID / PGID** : l'utilisateur du NAS qui possède la musique. En SSH : `id nom` donne
   `uid=…` et `gid=…`. Le conteneur tourne sous cet utilisateur et prend `/data` à son nom.
2. **`/data` sur un disque local** (volume, pool, cache), jamais sur un partage SMB ou
   NFS : la base SQLite n'y supporte pas le verrouillage.
3. **La musique** peut être n'importe où, partages réseau montés par le NAS compris. Les
   changements sur un partage ne sont pas signalés au conteneur : le rescan périodique
   (Réglages › Stockage) les rattrape. Montée en `:ro`, l'écriture des tags et le
   renommage échouent proprement : `:rw` pour les utiliser.

**Premier démarrage** : le code d'installation s'affiche dans les journaux du conteneur
(et reste dans `/data/install.token`). Ouvrez `http://<nas>:3000/install`, saisissez-le.

**Mise à jour** : récupérer la nouvelle image puis recréer le conteneur ; les données
de `/data` sont reprises telles quelles (les migrations de la base s'appliquent seules).

**Ports** (réseau hôte) : 3000/tcp interface et API (`PORT`), 8200/tcp DLNA, 8201/tcp
flux vers les lecteurs réseau, 1900/udp SSDP, 5353/udp mDNS. Couper l'annonce mDNS :
`MDNS_ENABLED=false`.

**AirPlay 2** (à l'essai, éteint par défaut) : réseau hôte obligatoire. L'appareil interroge le
serveur en UDP, sur un port différent à chaque session : le pare-feu du NAS doit laisser entrer
l'UDP venant du réseau local (jamais d'Internet).

**Accès depuis l'extérieur** (4G, hors de la maison) : n'ouvrez aucun de ces ports sur la box, voir [ACCES_EXTERIEUR.md](ACCES_EXTERIEUR.md).

## Synology (DSM 7.2+, Container Manager)

1. Dossiers : `/volume1/docker/rustmusic` (données) et votre dossier de musique.
2. PUID/PGID : le premier utilisateur créé a l'uid **1026**, le groupe `users` le gid **100**
   (vérifiez avec `id` en SSH).
3. Container Manager › **Projet** › Créer : chemin `/volume1/docker/rustmusic`, source
   « Créer docker-compose.yml », collez [`compose.host.yaml`](../deploy/docker/compose.host.yaml)
   en remplaçant les chemins (`/volume1/docker/rustmusic:/data`, `/volume1/music:/music:rw`)
   et PUID/PGID.
4. DAC USB : DSM charge rarement les pilotes audio USB ; sans `/dev/snd` sur le NAS,
   retirez la section `devices`.

## Unraid

1. Copiez [`deploy/unraid/rustmusic-server.xml`](../deploy/unraid/rustmusic-server.xml) dans
   `/boot/config/plugins/dockerMan/templates-user/`.
2. Docker › **Add Container** › Template : *RustMusic-Server*.
3. Valeurs par défaut prévues pour Unraid : réseau hôte, PUID **99** (nobody), PGID **100**
   (users), données dans `/mnt/user/appdata/rustmusic` (sur le cache).

## TrueNAS SCALE (24.10 « Electric Eel » et suivantes)

1. Datasets : `pool/apps/rustmusic` (données), et celui de la musique.
2. PUID/PGID : l'utilisateur **apps** a l'uid/gid **568** ; donnez-lui la lecture (ou
   l'écriture, pour les tags) sur le dataset de musique (ACL).
3. Apps › Discover › **Install via YAML** : [`compose.host.yaml`](../deploy/docker/compose.host.yaml)
   avec `/mnt/pool/apps/rustmusic:/data`, `/mnt/pool/music:/music:rw`, PUID/PGID 568.

## QNAP (Container Station 3)

1. Dossiers : `/share/Container/rustmusic` (données), `/share/Music`.
2. PUID/PGID : `id` en SSH (souvent 1000/100 pour le premier utilisateur).
3. Container Station › **Applications** › Créer : collez [`compose.host.yaml`](../deploy/docker/compose.host.yaml)
   avec ces chemins.

## OpenMediaVault 7 (extension compose)

1. Services › Compose › **Fichiers** › Ajouter : [`compose.host.yaml`](../deploy/docker/compose.host.yaml).
2. Données sous `/srv/dev-disk-by-uuid-…/appdata/rustmusic`, PUID/PGID donnés par `id`.

## Raspberry Pi, serveur Linux

Docker et le plugin compose, puis :

```sh
mkdir rustmusic && cd rustmusic
curl -O https://raw.githubusercontent.com/larevuegeek/rustmusic-server/main/deploy/docker/compose.host.yaml
# chemins, PUID/PGID (`id`), puis :
docker compose -f compose.host.yaml up -d
docker logs rustmusic   # code d'installation
```

Sans Docker : binaire et service systemd, voir [DEPLOIEMENT.md](DEPLOIEMENT.md).
