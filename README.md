# Brass Heavens

An incremental game about a brass orrery. Spheres turn on gear trains; when their periods fall into
simple ratios they ring together, and resonance is what earns. Tune the machine, take Dawn, light
constellations, open new Halls, and work toward the Great Chord.

Everything is Rust compiled to WebAssembly:

| Crate | What |
|---|---|
| `crates/engine` | The game's rules: state, tuning, time, prestige, the Harmonist, saves. No I/O. |
| `crates/game` | The game in the browser: Leptos UI, Canvas 2D orrery, Web Audio, saves, the playtest recorder, and the Harmonist's Web Worker. Built by Trunk. |
| `crates/admin` | The playtest review dashboard at `/admin/`: players, pacing funnel, growth charts, replays. Built by Trunk. |
| `crates/worker` | The Cloudflare Worker behind `/api/` (D1): playtest ingest, deletion, and the admin API. Built by worker-build. |

The playtest records how friends play, with their consent, so the game can be tuned.

## Develop

Needs the Rust toolchain in `rust-toolchain.toml` (installed by `rustup` on first use),
[Trunk](https://trunkrs.dev) 0.22, `cargo install worker-build --version ^0.9 --locked`, and Node
for Wrangler and the browser tests.

```sh
(cd crates/game && trunk serve)   # the game alone at http://localhost:8080
scripts/check-rust.sh             # format, lint (native and wasm32), and all Rust tests
npm ci
npm run build                     # the site into dist/: the game at /, the dashboard at /admin/
npm run e2e                       # builds the site, starts the Worker on a local database, runs the browser tests (installed Chrome)
```

The local Worker needs `npx wrangler d1 migrations apply brass-heavens-playtest --local` once, and
`ADMIN_TOKEN=…` in `.dev.vars` (gitignored) for the admin endpoints.

The balance bot plays the real engine and prints when each pacing milestone happens:
`cargo run -p brass-engine --release --bin bot -- 10` (hours).

Some Rust tests compare against fixtures recorded from the original TypeScript implementation
(`crates/*/tests/fixtures`). They are frozen data; the TypeScript and the scripts that recorded them
were last present at commit `de95a17`.

## Deploy

GitHub Actions lints and tests the Rust on every push and pull request, then builds the site and
the Worker and runs the browser tests against them on a local `wrangler dev`. Pushes to `main`
then apply D1 migrations and deploy with Wrangler. The deploy job needs these repository secrets:

| Secret | What |
|---|---|
| `CLOUDFLARE_API_TOKEN` | A Cloudflare API token with Workers Scripts: Edit and D1: Edit |
| `CLOUDFLARE_ACCOUNT_ID` | The Cloudflare account id |
| `GAME_URL` | Optional: the live URL, for a post-deploy smoke test |

The admin token is a Worker secret (`wrangler secret put ADMIN_TOKEN`) and is not part of CI.

## Design

The design and the implementation plans are in `docs/superpowers/`.
