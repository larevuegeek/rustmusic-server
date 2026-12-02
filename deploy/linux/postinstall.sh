#!/bin/sh
# Après installation ou mise à jour : compte système, dossier de données, service.
set -e

if ! getent passwd rustmusic >/dev/null 2>&1; then
    useradd --system --home-dir /var/lib/rustmusic --no-create-home \
        --shell /usr/sbin/nologin --comment "RustMusic Server" rustmusic 2>/dev/null \
    || useradd -r -d /var/lib/rustmusic -M -s /sbin/nologin rustmusic
fi
# Lecture sur la carte son du serveur
if getent group audio >/dev/null 2>&1; then
    usermod -a -G audio rustmusic 2>/dev/null || true
fi

mkdir -p /var/lib/rustmusic
chown -R rustmusic:rustmusic /var/lib/rustmusic
chmod 0750 /var/lib/rustmusic

if [ -d /run/systemd/system ]; then
    systemctl daemon-reload
    systemctl enable rustmusic-server >/dev/null 2>&1 || true
    # Installation : démarrage ; mise à jour : redémarrage sur le nouveau binaire
    systemctl restart rustmusic-server || true
    cat <<'MSG'

RustMusic Server is running: http://localhost:3000
First start: open it and enter the installation code:
    sudo cat /var/lib/rustmusic/install.token
Settings: /etc/rustmusic-server/rustmusic-server.env

MSG
fi
exit 0
