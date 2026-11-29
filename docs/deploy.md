# Deploying the site (ad2028.com)

The client in `web/` is a static site (Vite build + the core as `.wasm`). It is served by
**Cloudflare Workers Static Assets**: `web/wrangler.jsonc` points at `web/dist` and binds the custom
domains `ad2028.com` and `www.ad2028.com` (there is no Worker script yet; the multiplayer relay with
Durable Objects arrives in Stage 3 under `server/`).

Security headers (CSP with `wasm-unsafe-eval`, `nosniff`, ...) and cache rules live in `web/public/_headers`.
If you add anything the page loads from another origin (analytics, fonts, a relay on another host),
widen the CSP there on purpose, not by accident.

## Status

The first automatic deploy ran on 2026-11-29 (push to `main` after PR #3): wrangler uploaded the 6 built assets and reported the custom
domains `ad2028.com` and `www.ad2028.com`. The one-time setup below has therefore been done. Not verified from a cloud session: the live
site in a browser, and the headers as served by Cloudflare (open the Network tab on `/` and look for `content-security-policy`).

## One-time setup (already done for this repository)

1. The domain must be an **active zone** in the same Cloudflare account that will own the Worker.
2. The apex `ad2028.com` and `www` must **not** already have DNS records of their own: a Custom Domain
   creates them, and refuses if the hostname has externally managed records. Delete old A/AAAA/CNAME
   records for those two names first.
3. Create an API token (Cloudflare dashboard → My Profile → API Tokens) from the template
   **Edit Cloudflare Workers**, limited to this account and the zone `ad2028.com`. If a deploy fails on
   the custom domain, also give it **Zone → DNS → Edit** on that zone. (The token the owner created works for the current
   deploy; its exact permissions were not recorded.)
4. In GitHub → Settings → Secrets and variables → Actions, add the repository secrets
   `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` (the account id is on the Workers & Pages overview page).
   Optionally create the GitHub environment `production` and add required reviewers there.
   Never put these values in the repository.

## Automatic deploys

`.github/workflows/ci.yml` builds the core to WASM, lints, tests and builds the client on every PR.
On a push to `main`, once the `rust` and `web` jobs pass, the `deploy` job runs `wrangler deploy`.
Without the two secrets it is skipped with a notice. `cloudflare/wrangler-action` installs `wrangler@4` itself in the CI workspace
(it edits `web/package.json` there, never in the repository).

## Manual deploy (from a machine with the toolchain)

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
cd web && npm ci && npm run build:wasm
npx wrangler@4 login          # once
npm run deploy                # npm run build, then wrangler deploy
```

## Local preview

```bash
cd web && npm run build:wasm && npm run dev     # Vite dev server
npm run build && npx wrangler@4 dev             # same assets/headers handling as production
```


## Relay (`server/`, Stage 3)

The multiplayer relay is a **separate Worker** (`ad2028-relay`, Durable Objects `RoomDO` and `LimiterDO`) served at `relay.ad2028.com`;
`server/wrangler.jsonc` also defines a `staging` environment (`relay-staging.ad2028.com`, allowed origin `https://staging.ad2028.com`).

```bash
cd server && npm ci
npx wrangler dev --port 8787 --local     # local relay (copy .dev.vars.example to .dev.vars first)
npm run deploy                           # production; add --env staging for staging
```

* The API token needs, in addition to the permissions listed above, **Workers Scripts: Edit** for the account (Durable Objects are included)
  and DNS edit for the `ad2028.com` zone to create the custom domain.
* Variables: `ALLOWED_ORIGINS` (comma separated), `ALLOW_LOCALHOST=1` only in development, `ROOM_CREATE_BURST` (default 5 rooms per IP, refilled 5/min).
* The site's CSP (`web/public/_headers`) allows `connect-src` to `https://relay.ad2028.com` and `wss://relay.ad2028.com`.
* The CI job `deploy-relay` (main only) deploys the relay when the same two secrets are set; it is skipped otherwise.
* Rollback: `npx wrangler rollback` in `server/` (and in `web/` for the site).
* **Not verified from a cloud session:** a real deployment, the custom domain, Durable Object billing/CPU, and the production CSP. Everything else was
  exercised against `wrangler dev` (workerd) by the integration and Playwright suites.
