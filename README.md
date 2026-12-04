# Pancake2 — Messenger staff inbox (MVP)

Staff never chat in Messenger itself. Customers write on Facebook Messenger; agents reply in a shared browser inbox.

**Scope (v1):** Facebook Messenger webhook ingest, conversation list, thread view, reply via Graph API, assign agent.  
**Out of scope:** orders, inventory, chatbot, Instagram/Zalo.

## Stack

| Piece | Tech |
|-------|------|
| API | Rust (Axum) + SQLite |
| Web | React + Vite (TypeScript) |
| Realtime | HTTP polling (~2.5s) |

```
pancake2/
  api/                 # Rust webhook + inbox API (+ Dockerfile)
  web/                 # React staff UI (+ Dockerfile, nginx)
  docker-compose.yml   # UI :5173, API :8080, SQLite volume api-data
  .env.example         # documented env vars (no secrets)
```

## Quick start (Docker)

Requires Docker Desktop / Compose.

```bash
docker compose up --build -d
```

Open **http://localhost:5173** — nginx serves the React inbox and proxies `/api` to the Rust API.  
SQLite lives in the `api-data` volume (no external DB). Demo login works without Meta secrets.

Stop:

```bash
docker compose down
```

Optional: hit the API directly at http://localhost:8080/health. Pass Meta env vars via a `.env` file or `docker compose` environment if you want real webhook/Graph send.

## Quick start (local without Docker)

### 1. API

```bash
cd api
cp .env.example .env
# Optionally fill Meta vars; without them, webhook verify / Graph send are limited,
# but demo inbound + local reply storage still work.
cargo run
```

API listens on `http://127.0.0.1:8080`.

### 2. Web

```bash
cd web
npm install
npm run dev
```

Open `http://127.0.0.1:5173`. Vite proxies `/api/*` to the Rust server.

### Demo staff logins

Seeded on first API boot (password for all: `password`):

| Email | Name | Role |
|-------|------|------|
| alice@pancake.local | Alice | agent |
| bob@pancake.local | Bob | agent |
| admin@pancake.local | Admin | admin |

Use **Inject demo message** in the UI (or `POST /demo/inbound`) to create a fake customer thread without Meta.

## Meta App / Page setup

You must create these in [Meta for Developers](https://developers.facebook.com/). **Do not invent or commit real secrets.**

1. Create a Meta App → add the **Messenger** product.
2. Connect a Facebook **Page** and generate a **Page access token** with `pages_messaging`.
3. Choose a **Verify Token** (any string you invent) and put the same value in `META_VERIFY_TOKEN`.
4. Copy the **App Secret** into `META_APP_SECRET`.
5. Expose the API with HTTPS (ngrok, Cloudflare Tunnel, etc.):
   - Callback URL: `https://<public-host>/webhook`
   - Subscribe to `messages` (and related messaging fields as needed).
6. Meta will `GET /webhook` with `hub.mode`, `hub.verify_token`, `hub.challenge` — the API echoes the challenge when the verify token matches.
7. Inbound messages arrive as `POST /webhook`. If `META_APP_SECRET` is set, `X-Hub-Signature-256` is validated. If it is empty (local only), signature checks are skipped.

### Required environment variables

See [`.env.example`](./.env.example) and [`api/.env.example`](./api/.env.example):

| Variable | Purpose |
|----------|---------|
| `HOST` / `PORT` | API bind address |
| `DATABASE_URL` | SQLite path (`sqlite:./data/pancake.db`) |
| `META_VERIFY_TOKEN` | Webhook verification token you configure in Meta |
| `META_APP_SECRET` | App secret for webhook signature validation |
| `META_PAGE_ACCESS_TOKEN` | Page token for outbound Graph API replies |
| `META_GRAPH_VERSION` | Graph API version (default `v21.0`) |

Without `META_PAGE_ACCESS_TOKEN`, replies are still stored in SQLite and shown in the inbox; Graph send is skipped with a warning log (useful for UI development).

## API surface (MVP)

| Method | Path | Notes |
|--------|------|-------|
| GET | `/health` | Liveness |
| GET/POST | `/webhook` | Meta verify + ingest |
| POST | `/demo/inbound` | Local fake customer message |
| POST | `/auth/login` | `{ email, password }` → token |
| GET | `/auth/me` | Current agent |
| GET | `/agents` | Assignable agents |
| GET | `/conversations` | Inbox list |
| GET | `/conversations/:id/messages` | Thread (marks read) |
| POST | `/conversations/:id/messages` | Reply via Graph API |
| PATCH | `/conversations/:id/assign` | `{ agent_id }` or `null` |

Auth: `Authorization: Bearer <token>` on staff routes.

## License

Private MVP scaffold.
