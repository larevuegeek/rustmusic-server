#!/bin/sh
# Démarrage du conteneur : le serveur tourne sous l'utilisateur du NAS qui possède la
# musique (PUID/PGID, comme les images linuxserver.io), jamais en root.
#
#   PUID / PGID   utilisateur et groupe (Synology : 1026/100, Unraid : 99/100…), 1000 par défaut
#   /dev/snd      monté (carte son, DAC USB) : le groupe audio de l'hôte est ajouté
#
# Lancé avec `user:` (déjà non root), le script passe la main directement.
set -e

if [ "$(id -u)" != "0" ]; then
    exec rustmusic-server "$@"
fi

PUID="${PUID:-1000}"
PGID="${PGID:-1000}"

# L'utilisateur interne prend l'identité demandée (-o : un identifiant déjà pris est permis).
if [ "$(id -g rustmusic)" != "$PGID" ]; then
    groupmod -o -g "$PGID" rustmusic
fi
if [ "$(id -u rustmusic)" != "$PUID" ]; then
    usermod -o -u "$PUID" -g "$PGID" rustmusic
fi

# /data appartient à cet utilisateur. Le parcours complet n'a lieu qu'au premier
# démarrage ou après un changement de PUID/PGID.
if [ "$(stat -c '%u:%g' /data)" != "$PUID:$PGID" ]; then
    echo "Droits de /data attribués à $PUID:$PGID"
    chown -R "$PUID:$PGID" /data
fi

# Carte son : les groupes propriétaires des périphériques de /dev/snd.
groups="$PGID"
if [ -d /dev/snd ]; then
    for gid in $(stat -c '%g' /dev/snd/* 2>/dev/null | sort -u); do
        groups="$groups,$gid"
    done
fi

exec setpriv --reuid="$PUID" --regid="$PGID" --groups="$groups" --inh-caps=-all \
    env HOME=/home/rustmusic rustmusic-server "$@"
