# Image de RustMusic Server (x86_64 et ARM64 : NAS, Raspberry Pi).
#
# Karbon et karbon-audio viennent de crates.io : le contexte de build est le
# dossier du serveur.
# Images publiées : ghcr.io/larevuegeek/rustmusic-server (.github/workflows/docker.yml).
#
#   docker build -f deploy/docker/Dockerfile -t rustmusic-server .
#   docker buildx build --platform linux/amd64,linux/arm64 -f deploy/docker/Dockerfile -t rustmusic-server .

# ─── Interface web (SvelteKit, build statique) ───
FROM node:22-bookworm-slim AS web
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
# La version affichée par l'interface est lue dans backend/Cargo.toml.
COPY backend/Cargo.toml ../backend/Cargo.toml
RUN npm run build

# ─── Serveur (l'interface est embarquée dans le binaire) ───
FROM rust:1-bookworm AS server
RUN apt-get update && apt-get install -y --no-install-recommends cmake clang && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY backend backend
COPY --from=web /src/frontend/build frontend/build
RUN cargo build --release --locked -p rustmusic-server

# ─── Image finale ───
# libasound2 : sortie carte son (ALSA, chargée à l'exécution) quand /dev/snd est monté ;
# curl : healthcheck ; passwd/util-linux : PUID/PGID (entrypoint.sh).
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata libasound2 curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 1000 --user-group --create-home rustmusic && mkdir -p /data && chown rustmusic:rustmusic /data
# Métadonnées OCI (version, révision et date : ajoutées par .github/workflows/docker.yml).
# `source` relie l'image publiée sur GHCR au dépôt.
LABEL org.opencontainers.image.title="RustMusic Server" \
      org.opencontainers.image.description="Serveur de musique audiophile auto-hébergé : bibliothèque, lecture bit-perfect, streaming sans perte, DSD et SACD ISO, DLNA, UPnP/Sonos/AirPlay, API Subsonic." \
      org.opencontainers.image.source="https://github.com/larevuegeek/rustmusic-server" \
      org.opencontainers.image.url="https://rustmusic.dev" \
      org.opencontainers.image.documentation="https://github.com/larevuegeek/rustmusic-server/tree/main/docs" \
      org.opencontainers.image.vendor="LaRevueGeeK" \
      org.opencontainers.image.licenses="GPL-3.0-only"
COPY --from=server /src/target/release/rustmusic-server /usr/local/bin/rustmusic-server
COPY deploy/docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod 755 /usr/local/bin/entrypoint.sh

# Base, secret du serveur, pochettes, sauvegardes et journaux : tout dans /data
ENV APP_ENV=production \
    PORT=3000 \
    DB_NAME=/data/rustmusic-server.db \
    PUID=1000 \
    PGID=1000
VOLUME ["/data"]
EXPOSE 3000

# État affiché par les NAS (Container Manager, Unraid, Portainer…)
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${PORT}/api/server" > /dev/null || exit 1

# Démarre en root le temps d'adopter PUID/PGID, puis le serveur tourne sous cet utilisateur.
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
