## What and why

<!-- What does this pull request change, and why? Link the issue: "Closes #123". -->

## How was it tested?

<!-- Formats, clients (browser, Subsonic app, DLNA/UPnP, Sonos, AirPlay, sound card), OS or NAS. -->

## Checklist

- [ ] `npm run check`, `npm test` and `npm run build` pass in `frontend/`
- [ ] `cargo test -p rustmusic-server` passes, with no new warnings
- [ ] New UI texts are in all five dictionaries (`frontend/src/lib/i18n/locales/`)
- [ ] App routes changed? `backend/src/openapi/rustmusic_api.json` is up to date
- [ ] User-visible change? An entry is added under `## [Unreleased]` in `CHANGELOG.md`
- [ ] Code follows the conventions of [CONTRIBUTING.md](../CONTRIBUTING.md) (French comments, controller → service → repository)
