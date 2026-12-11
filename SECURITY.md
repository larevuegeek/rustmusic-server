# Security policy

## Supported versions

RustMusic Server is young: security fixes go into the latest release only. Please update
before reporting, and keep your server up to date (the web UI shows when a new version is
available: **Settings › About**).

| Version | Supported |
|---|---|
| 0.5.x (latest) | yes |
| older | no |

## Reporting a vulnerability

**Please do not open a public issue, discussion or pull request for a security problem.**

Report it privately, by either:

- **GitHub private vulnerability reporting**: the
  [Report a vulnerability](https://github.com/larevuegeek/rustmusic-server/security/advisories/new)
  button in the *Security* tab of the repository (preferred);
- **email**: [contact@rustmusic.dev](mailto:contact@rustmusic.dev), with "SECURITY" in the
  subject.

Please include:

- the affected version (Settings › About, or `GET /api/server`) and the install method
  (Docker image, NAS template, binary, service);
- what an attacker can do, and from where (local network, Internet behind a reverse
  proxy, authenticated user or not, which role);
- steps to reproduce or a proof of concept, and any relevant logs (remove passwords,
  tokens and personal paths).

You will get an acknowledgement within a few days. Once the issue is confirmed, a fix is
prepared privately, released, and then published as a GitHub security advisory crediting
you (unless you prefer to stay anonymous). Please give us a reasonable delay before any
public disclosure.

## Fraudulent replies in issues

Automated accounts sometimes reply to issues with a convincing message that ends with a
command to paste (`curl … | sh`, PowerShell), a script or an archive to download. **Never run
it**: RustMusic maintainers never ask you to run a command or to download a fix from anywhere
other than the Releases of this repository, the Docker image
`ghcr.io/larevuegeek/rustmusic-server` or rustmusic.dev.

A repository action hides such messages automatically. If one slips through, report it to
GitHub (… → Report content) and to [contact@rustmusic.dev](mailto:contact@rustmusic.dev).

## Scope

In scope: the server (`backend/`), its embedded web interface (`frontend/`), the Docker
image and the deployment files of this repository (`deploy/`). For example:
authentication, sessions and 2FA bypass, access to another user's or profile's data,
path traversal outside the configured libraries, server-side request forgery through
covers, podcasts or radios, injection, CSRF, XSS in the web UI.

Out of scope:

- the audio engine's decoding robustness is in scope for
  [karbon-audio](https://github.com/larevuegeek/karbon-audio), please report it there
  (a crash of the server on a crafted file is still welcome here);
- third-party services (Deezer, MusicBrainz, LRCLIB, Last.fm, ListenBrainz, podcast
  and radio directories) and Subsonic client apps;
- findings that need the server's own administrator account or shell access to the host;
- the local-network services listed below when they are exposed to the Internet against
  the documentation.

## What must never be exposed to the Internet

Some services are designed for the local network only. **Do not forward these ports**
from your router or open them in a firewall:

| Port | Service | Why |
|---|---|---|
| `3000/tcp` | web UI, API, Subsonic | plain HTTP: only behind an HTTPS reverse proxy or a tunnel |
| `8200/tcp` | DLNA server | **no authentication**: the whole shared library is readable |
| `8201/tcp` | streams to network players | meant for local devices |
| `1900/udp` | SSDP discovery | local protocol, abused for amplification attacks |
| `5353/udp` | mDNS announcement | link-local by nature (`MDNS_ENABLED=false` turns it off) |

For remote access (Tailscale, Cloudflare Tunnel, HTTPS reverse proxy, `TRUSTED_PROXIES`),
follow [docs/ACCES_EXTERIEUR.md](docs/ACCES_EXTERIEUR.md). Enable two-factor
authentication on every account reachable from the Internet, administrators first.
