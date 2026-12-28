<p align="center">
  <img src="docs/images/banner.webp" alt="RustMusic Server: home screen on desktop and an album on mobile" width="100%">
</p>

<p align="center">
  <b>Your hi-res music library, self-hosted.</b><br>
  Bit-perfect playback, lossless streaming to every screen, DSD and SACD included.<br>
  One small Rust binary or a Docker image, for your PC, NAS or Raspberry Pi.
</p>

<p align="center">
  <a href="https://github.com/larevuegeek/rustmusic-server/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/larevuegeek/rustmusic-server/ci.yml?branch=main&label=CI" alt="CI"></a>
  <a href="https://github.com/larevuegeek/rustmusic-server/releases"><img src="https://img.shields.io/github/v/release/larevuegeek/rustmusic-server?include_prereleases" alt="Release"></a>
  <a href="https://github.com/larevuegeek/rustmusic-server/pkgs/container/rustmusic-server"><img src="https://img.shields.io/badge/docker-ghcr.io-2496ED?logo=docker&logoColor=white" alt="Docker image"></a>
  <img src="https://img.shields.io/badge/arch-amd64%20%7C%20arm64-555" alt="amd64 and arm64">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="GPL-3.0"></a>
</p>

---

RustMusic Server keeps your music where it lives (your disks, your NAS) and plays it everywhere: in the browser, in the RustMusic apps, on your amplifier, your Sonos or any DLNA device, and in Subsonic apps. Files your device can play are sent untouched, bit for bit. Everything else (DSD, SACD images, APE, WMA…) is converted on the fly to the best format that device accepts.

It is the server edition of [RustMusic](https://rustmusic.dev), built on [karbon-audio](https://github.com/larevuegeek/karbon-audio), an audio engine written from scratch in pure Rust: no FFmpeg, no codec dependencies.

## Highlights

- **Every format, bit-perfect.** FLAC, ALAC, WAV/AIFF, APE, WavPack, TTA, MP3, AAC, Vorbis, Opus, WMA, DTS, AC-3, **DSD (DSF/DFF)** and **SACD ISO images**, indexed track by track. Hi-res PCM and DSD128+ included.
- **A beautiful web player.** Home that picks up where you left off, albums, artists, genres, decades, composers, folders, smart playlists, mixes, synced lyrics. Works on phones too.
- **Smart streaming.** Each client says what it can decode, and the server sends the original file or converts it (FLAC, then WAV, then AAC). Multichannel is downmixed for stereo devices. A data saver mode streams AAC on mobile networks.
- **Offline downloads that resume.** Converted downloads go through a size-limited cache with automatic cleanup, so phones get a real file size and resumable transfers.
- **Your speakers, your amp.** Play on the server's own sound card (bit-perfect, exclusive mode, DoP), or send music to UPnP/DLNA renderers, Sonos and AirPlay, and control a network amplifier.
- **Open to your other apps.** A built-in DLNA server, a Subsonic-compatible API (Symfonium, DSub, play:Sub, Substreamer…), and an OpenAPI-documented REST API.
- **Pair an app in seconds.** Scan a QR code with RustMusic mobile, or type a short code into RustMusic Desktop. The server is also discoverable on the local network (mDNS).
- **A library you can tidy up.** Tag editor with cover art, batch edits and renames with undo, multi-artist splitting, missing file repair.
- **More than albums.** Podcasts (subscriptions, downloads, chapters), thousands of internet radios, Last.fm and ListenBrainz scrobbling.
- **Built for families and NAS.** Several users and profiles, two-factor authentication, database backups. Multi-arch Docker image (amd64, arm64) with PUID/PGID, ready for Synology, QNAP, Unraid and TrueNAS.
- **Six languages.** English, French, German, Spanish, Italian and Russian.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/images/album.webp" alt="An album page: cover, quality badge, track list"><br><sub><b>Albums</b>: quality at a glance (here FLAC 24-bit / 96 kHz)</sub></td>
    <td width="50%"><img src="docs/images/albums.webp" alt="The album grid with hi-res badges and filters"><br><sub><b>Your library</b>: filters, sorting, hi-res badges</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/artist.webp" alt="An artist page"><br><sub><b>Artists</b>: portraits, discography</sub></td>
    <td><img src="docs/images/playlist.webp" alt="A playlist"><br><sub><b>Playlists</b>: classic and smart ones</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/lyrics.webp" alt="Synced lyrics panel"><br><sub><b>Synced lyrics</b>: from .lrc files or online</sub></td>
    <td><img src="docs/images/pairing.webp" alt="Pairing a mobile app with a QR code"><br><sub><b>Apps</b>: pair your phone with a QR code</sub></td>
  </tr>
</table>

<p align="center"><img src="docs/images/mobile.webp" alt="RustMusic Server on a phone" width="300"></p>

<sub>Artists, albums and covers shown here are fictional demo content.</sub>

## Quick start

### Docker (recommended)

```yaml
# compose.yaml
services:
  rustmusic:
    image: ghcr.io/larevuegeek/rustmusic-server:latest
    container_name: rustmusic
    restart: unless-stopped
    ports:
      - "3000:3000"
    environment:
      TZ: Europe/Paris
      PUID: "1000"   # owner of your music files
      PGID: "1000"
    volumes:
      - ./rustmusic-data:/data          # database, covers, backups, logs
      - /path/to/your/music:/music:ro   # use :rw to let the tag editor write
```

```sh
docker compose up -d
docker compose logs rustmusic   # shows the one-time installation code
```

Open `http://<your-server>:3000`, enter the installation code, create your account and point the wizard to `/music`. Then start the first scan from the dashboard.

For network players (DLNA, UPnP, Sonos, AirPlay) and LAN discovery, use host networking: see [`deploy/docker/compose.host.yaml`](deploy/docker/compose.host.yaml).

AirPlay 2 (on trial, off by default) needs it too, and the machine's firewall must let in UDP from the local network: the device queries the server on a port that changes with every session.

### NAS

Step-by-step guides for **Synology**, **QNAP**, **Unraid** (template included) and **TrueNAS**: [docs/NAS.md](docs/NAS.md).

### Binaries

Download the archive for your system from the [releases page](https://github.com/larevuegeek/rustmusic-server/releases): Windows x64, Linux x64 and ARM64, macOS (Apple Silicon and Intel). Unpack it and run `rustmusic-server`; the web interface is built in. A systemd unit (Linux) and a service installer (Windows) are included. More in [docs/DEPLOIEMENT.md](docs/DEPLOIEMENT.md).

## Listen from anywhere

| Client | How |
|---|---|
| Any browser | The built-in web player, at the server's address |
| RustMusic Desktop and mobile | *Settings › Mobile apps › Connect a device*: scan the QR code or type the code |
| Subsonic apps | *Settings › Mobile apps › Create access*, then add a Subsonic server in the app |
| DLNA / UPnP devices | Enable the DLNA server in *Settings › Network & DLNA* |
| Amplifier, Sonos, AirPlay | Pick the device in the player's output menu |

Away from home, put the server behind HTTPS: Tailscale, Cloudflare Tunnel or a reverse proxy (Caddy, Nginx, Traefik). The guide explains each option: [docs/ACCES_EXTERIEUR.md](docs/ACCES_EXTERIEUR.md).

## Configuration

Environment variables, all optional:

| Variable | Default | Purpose |
|---|---|---|
| `PORT` | `3000` | Listening port |
| `DB_NAME` | data folder of the OS (`/data/rustmusic-server.db` in Docker) | Database; its folder also holds covers, backups and logs |
| `PUID`, `PGID` | `1000` | Docker: user and group the server runs as |
| `TRUSTED_PROXIES` | empty | Reverse proxy addresses allowed to set `X-Forwarded-*` |
| `MDNS_ENABLED` | `true` | Announce the server on the local network for the apps |
| `TZ` | `UTC` | Time zone (Docker) |

Everything else (libraries, users, outputs, DLNA, conversion cache, online services, e-mail) is set from the web interface. The full list is in [docs/DEPLOIEMENT.md](docs/DEPLOIEMENT.md).

Lost password and no e-mail set up? `rustmusic-server reset-password <user>` prints a temporary password to change at the next sign-in (in Docker: `docker exec -it --user 1000:1000 rustmusic rustmusic-server reset-password <user>`). Run it without a user to list the accounts.

## Documentation

The detailed guides are written in French:

- [Deployment](docs/DEPLOIEMENT.md): binaries, services, HTTPS, environment
- [NAS](docs/NAS.md): Synology, QNAP, Unraid, TrueNAS
- [Access from outside](docs/ACCES_EXTERIEUR.md): Tailscale, Cloudflare Tunnel, reverse proxies
- API reference: served by your server at `/api/docs` (OpenAPI)
- Audio engine: [karbon-audio](https://github.com/larevuegeek/karbon-audio) and its [docs](https://github.com/larevuegeek/karbon-audio/tree/main/docs)

## Built with

- [karbon-audio](https://github.com/larevuegeek/karbon-audio): decoding, bit-perfect output and transcoding, in pure Rust
- [Karbon](https://crates.io/crates/karbon-framework): the web framework (axum, SQLite)
- [SvelteKit](https://svelte.dev) and Tailwind CSS for the web interface

## Contributing

Bug reports, ideas and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). To report a security issue, please follow [SECURITY.md](SECURITY.md) rather than opening a public issue. Changes are listed in the [changelog](CHANGELOG.md).

## License

RustMusic Server is free software under the [GNU General Public License v3.0](LICENSE).
