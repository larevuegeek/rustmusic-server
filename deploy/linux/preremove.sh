#!/bin/sh
# Avant désinstallation : arrêt du service. Une mise à jour (deb « upgrade », rpm « 1 »)
# le laisse tourner, postinstall le redémarre. Les données de /var/lib/rustmusic restent.
set -e

case "$1" in
    upgrade|1) exit 0 ;;
esac

if [ -d /run/systemd/system ]; then
    systemctl disable --now rustmusic-server >/dev/null 2>&1 || true
fi
exit 0
