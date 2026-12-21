# Contributing to RustMusic Server

Thanks for your interest! Bug reports, ideas and pull requests are welcome.

- **Bugs and ideas**: open an [issue](https://github.com/larevuegeek/rustmusic-server/issues/new/choose)
  with the matching form. For a large change, please discuss it in an issue first.
- **Security problems**: never in a public issue, see [SECURITY.md](SECURITY.md).
- **Audio decoding** (a file that plays wrong, an unsupported codec): the engine lives in
  [karbon-audio](https://github.com/larevuegeek/karbon-audio).

## Development setup

Requirements:

- **Rust** stable (edition 2024), with `rustup`;
- **Node.js 22** and npm;
- the **Karbon CLI** (optional but handy): `cargo install karbon-cli`.

```sh
git clone https://github.com/larevuegeek/rustmusic-server
cd rustmusic-server
npm ci --prefix frontend
karbon dev
```

`karbon dev` builds and runs the server on port 3000 (rebuilt on every save in
`backend/src`) and Vite on port 5173 (hot reload). On first start, the install code is
printed in the console and the wizard opens in the browser. Without the Karbon CLI,
`npm install && npm run dev` at the root does the same, without automatic rebuilds.

> While karbon-audio and karbon-framework updates are waiting to be published on
> crates.io, the root `Cargo.toml` may contain a `[patch.crates-io]` section pointing to
> sibling checkouts (`../karbon-audio`, `../karbon/karbon-framework`). Clone them next to
> this repository, or remove the section if the published versions are enough.

## Checks before a pull request

```sh
# Frontend (in frontend/)
npm run check     # svelte-check / TypeScript
npm test          # vitest
npm run build     # static build, embedded by the server in release mode

# Backend (at the root)
cargo test -p rustmusic-server
cargo build --release -p rustmusic-server   # or: karbon build
```

CI runs the same checks on Windows, Linux and macOS. Please keep the build free of
warnings.

## Conventions

- **Language**: code comments, doc comments, log and error messages are written in
  **French**, like the rest of the code base. User-facing texts go through the i18n
  dictionaries (`frontend/src/lib/i18n/locales/*.json`: fr, en, es, de, it, ru): add every
  new key to all six. Counted texts go through `$tc(n, one, other)`, which also reads the
  Russian `_one`, `_few` and `_many` forms.
- **Backend layering**: `controller/` (HTTP, Karbon routes, validation messages) →
  `service/` (business logic) → `repository/` (SQL). Entities in `entity/`, request
  payloads in `request/`, responses in `response/`, validators in `validator/` (boolean
  predicates; messages stay in the controller).
- **`mod.rs` files are indexes**: they declare and re-export modules, no logic.
- **Database**: SQLite through sqlx; schema changes go in `backend/SQL/`.
- **API**: routes used by the apps are described in `backend/src/openapi/rustmusic_api.json`;
  keep it in sync when you change them.
- **Frontend**: SvelteKit (static adapter) with Svelte 5 runes, Tailwind CSS 4,
  TypeScript.
- Small, focused pull requests with a clear description are easier to review. Add tests
  next to the code you change when it makes sense.

## Releases

Maintainers only: update `CHANGELOG.md` (a `## [x.y.z]` section), bump the version in
`backend/Cargo.toml`, `frontend/package.json` and `APP_VERSION`
(`frontend/src/lib/config/whatsNew.ts`), then push a `vx.y.z` tag. The `Release` and
`Image Docker` workflows build the binaries, the GitHub release and the Docker image.

## License

By contributing, you agree that your contributions are licensed under the
[GPL-3.0-only](LICENSE) license of the project.
