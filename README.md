# Brass Heavens

An incremental game about a brass orrery. Spheres turn on gear trains; when their periods fall into
simple ratios they ring together, and resonance is what earns. Tune the machine, take Dawn, light
constellations, open new Halls, and work toward the Great Chord.

It runs in the browser: Svelte 5 and TypeScript, Canvas 2D and Web Audio, served from a Cloudflare
Worker with static assets. A small playtest API on the same Worker (D1) records how friends play,
with their consent, so the game can be tuned; the review page with replays is at `/admin/`.

## Develop

```sh
npm ci
npm run dev        # the game at http://localhost:5173
npm test           # unit tests (engine, recorder, replay, API validation)
npm run e2e        # browser tests against a production build (uses installed Chrome)
npm run bot        # the balance bot: plays the whole game and prints milestone times
```

The playtest API runs locally with `npx wrangler dev` after
`npx wrangler d1 migrations apply brass-heavens-playtest --local`; put `ADMIN_TOKEN=…` in `.dev.vars`
(gitignored) for the admin endpoints.

## Deploy

GitHub Actions runs the type checks, unit tests and browser tests on every push and pull request.
Pushes to `main` then apply D1 migrations and deploy with Wrangler. The deploy job needs these
repository secrets:

| Secret | What |
|---|---|
| `CLOUDFLARE_API_TOKEN` | A Cloudflare API token with Workers Scripts: Edit and D1: Edit |
| `CLOUDFLARE_ACCOUNT_ID` | The Cloudflare account id |
| `GAME_URL` | Optional: the live URL, for a post-deploy smoke test |

The admin token is a Worker secret (`wrangler secret put ADMIN_TOKEN`) and is not part of CI.

## Design

The design and the implementation plan are in `docs/superpowers/`.
