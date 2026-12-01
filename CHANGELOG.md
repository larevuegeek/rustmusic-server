# Changelog

All notable changes to RustMusic Server are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- Favourites (hearts) now show everywhere: in song lists of the Subsonic API (`starred`,
  so Symfonium, DSub and others see them), in the "Favourite" field of smart playlists and
  in the `favorite` field of the app API. Existing favourites are picked up on upgrade.

### Changed

- Release: both macOS archives (Apple Silicon and Intel) are built on one runner, so a
  missing macOS runner no longer blocks the whole release.

## [0.5.0] - 2026-12-01

First public release. RustMusic Server brings the features of the RustMusic 0.5 desktop
app to a headless, self-hosted server with an embedded web client: one binary for
Windows, macOS, Linux and ARM (NAS, Raspberry Pi), or a multi-architecture Docker image.
The version number follows the desktop app it grows out of.

### Highlights

- **In-house audio engine** ([karbon-audio](https://github.com/larevuegeek/karbon-audio)),
  pure Rust, no FFmpeg: FLAC, ALAC, APE, WavPack, TTA, WAV/AIFF, MP3, AAC/HE-AAC, Vorbis,
  Opus, Musepack, WMA, AC-3/E-AC-3, DTS and DTS-HD MA, DSF/DFF/DST and **SACD ISO**
  images, indexed track by track (the stereo area, or the multichannel one on discs
  without a stereo area).
- **Bit-perfect playback on the server**: sound card or USB DAC driven from the web UI
  (WASAPI exclusive, ALSA, CoreAudio), native DoP or DSD → PCM, gapless, ReplayGain,
  parametric equalizer (Equalizer APO / AutoEQ presets), multichannel folded down to
  stereo (ITU-R BS.775) when the output can't take it.
- **Lossless streaming to browsers and apps** with on-the-fly format negotiation: files
  are sent untouched when the client can play them (with `Range` support), otherwise
  transcoded to FLAC, then WAVE, then AAC; clients declare their codecs
  (`X-RustMusic-Codecs`) and channel limit (multichannel folded down to stereo), and an
  AAC mode (32–320 kbit/s) saves mobile data.
- **Network playback**: built-in DLNA/UPnP media server (shared libraries selectable),
  control of UPnP/DLNA renderers, Sonos and AirPlay speakers, and amplifier remote
  control (Denon/Marantz, Yamaha, Onkyo: volume, input, artwork).
- **Subsonic-compatible API** (1.16.1 with OpenSubsonic extensions) for existing mobile
  apps (Symfonium, DSub, play:Sub, Substreamer, Feishin…), with per-profile, revocable
  app passwords and AAC at the bitrate the app asks for.
- **RustMusic apps**: mDNS discovery (`_rustmusic._tcp`), QR code / short code pairing,
  per-device sessions with rotating refresh tokens, offline downloads (original, FLAC or
  AAC) served from a size-capped **transcode cache**, documented API (`/api/docs`,
  OpenAPI).

### Added

#### Installation and accounts

- Install wizard protected by a one-time installation code printed in the server logs:
  admin account and first library.
- Login by username or email, lockout after 5 failed attempts, password reset by email,
  login history with IP and browser, per-device sessions revocable one by one.
- Two-factor authentication (TOTP) with QR code.
- User administration: creation, email invitations, roles, deactivation, forced
  password change; SMTP settings with a test email.
- Listening profiles per account (avatar, colour), each with its own libraries,
  playlists, favourites and history.

#### Libraries

- Multiple libraries with several folders each, default library, relocation of a
  library root after a disk or share change.
- Fast incremental parallel scan with live progress, automatic rescan when folders
  change (filesystem watcher) and periodic rescan for network shares, prefetch from
  slow NAS shares during local playback.
- Views for tracks, albums, artists (portraits, discography, "appears on", similar
  artists), composers, genres, years and folders; instant search (Ctrl K); A–Z
  navigation; pinned albums and artists; half-star ratings; play counts.
- Multiple-artist splitting rules ("A feat. B", "A & B").
- Library audit (unreadable files, missing tags, duplicates) and statistics.
- Covers from embedded art, `cover.jpg`/`folder.jpg`, Deezer or upload, with cached
  thumbnails and blurred backgrounds; metadata lookup via Deezer and MusicBrainz
  (no account needed).

#### Tags

- Tag reading and writing for most formats (SACD images are read-only), single track
  or batch, in a spreadsheet-like tag editor (administrators only, since files are
  shared).
- Batch rename and file organisation from a pattern, with preview.
- Tag cleanup, and a journal of batch operations with **undo**.

#### Playback

- Web player with gapless playback, audio chain display (format, bit depth, sample rate,
  transcoded or not), Media Session integration (media keys, lock screen), sleep timer,
  queue with shuffle and repeat, recently played and liked tracks.
- Synced lyrics from `.lrc` files, tags or LRCLIB, scrolling lyrics panel, translated
  lyrics from side files (`Title.en.lrc`).
- Local output settings: device, exclusive mode, DoP, decoding quality, ReplayGain,
  gapless, equalizer.

#### Playlists and discovery

- Playlists: create, rename, reorder, pin; M3U import and export; automatic export to
  a folder.
- Smart playlists: dozens of fields plus any tag, nested AND/OR groups, limit and sort,
  live count, and ready-made recipes.
- Home page with resume, recently played and added, daily and genre mixes, listening
  statistics.

#### Online features (optional, off by default)

- Podcasts: search (Apple Podcasts directory), top charts, subscriptions, episodes,
  position and speed, chapters, downloads, OPML import and export.
- Internet radios: Radio Browser directory, favourites, now playing titles, history,
  stream choice, HLS streams in the browser.
- Scrobbling to Last.fm and ListenBrainz, per user.

#### Administration

- Database backups (hot copy, download, restore on next start), export and import of
  settings and playlists.
- Transcode cache settings (folder, size limit, concurrent conversions) and purge.
- Server name, public address, online features toggle, log viewer, server reset.
- Update check against GitHub releases, with release notes shown as "What's new".

#### Web interface

- Dark, light and high-contrast themes; French, English, Spanish, German and Italian.
- Installable PWA with a compact mini-player, mobile-friendly layout, keyboard
  shortcuts, background tasks panel with cancellation.

#### Deployment

- Single binary with the web UI embedded; Windows service and systemd unit.
- Its own data folder (`com.larevuegeek.rustmusic-server`), separate from RustMusic
  Desktop's: both can run on the same machine without sharing covers, backups or podcasts.
- Multi-architecture Docker image (amd64, arm64) on GHCR with `PUID`/`PGID`, health
  check, host-network compose file for DLNA, mDNS and network players, Unraid
  template, and guides for Synology, Unraid, TrueNAS, QNAP, OpenMediaVault and
  Raspberry Pi.
- Remote access guide (Tailscale, Cloudflare Tunnel, HTTPS reverse proxy with
  `TRUSTED_PROXIES`).

[Unreleased]: https://github.com/larevuegeek/rustmusic-server/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/larevuegeek/rustmusic-server/releases/tag/v0.5.0
