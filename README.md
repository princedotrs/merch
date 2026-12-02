# Task Manager — Rust API + React

A small full-stack task management app:

- **Backend** (`backend/`): Rust, Axum 0.8, SQLx 0.8 + PostgreSQL, Redis cache,
  Argon2id passwords, email-based two-factor login, JWT (HS256), role-based
  access control (Admin / Staff).
- **Frontend** (`frontend/`): React + Vite + TypeScript. Login with 2FA, an
  Admin screen (create / list / assign tasks, change status To do → In progress → Done)
  and a Staff screen ("My tasks").

The core acceptance check: James Bond (staff) calls `GET /tasks/view-my-tasks`
twice and gets **exactly 3 tasks**, first with `cache.hit = false`, then
`cache.hit = true`.

---

## Contents

1. [Architecture](#architecture)
2. [Tech stack](#tech-stack)
3. [Prerequisites](#prerequisites)
4. [Quick start](#quick-start)
5. [Backend setup](#backend-setup)
6. [Frontend setup](#frontend-setup)
7. [Seeding](#seeding)
8. [Validating the required workflow](#validating-the-required-workflow)
9. [API reference](#api-reference)
10. [Security](#security)
11. [Caching](#caching)
12. [Testing](#testing)
13. [Project structure](#project-structure)
14. [Final view-my-tasks response](#final-view-my-tasks-response)
15. [Screenshots](#screenshots)
16. [Trade-offs & limitations](#trade-offs--limitations)

---

## Architecture

```
                    ┌──────────────────────────────┐
  Browser  ───────► │ frontend/  (Vite dev :5173)  │
                    │ React + TS, AuthContext,     │
                    │ fetch wrapper (src/api/)     │
                    └──────────────┬───────────────┘
                                   │ JSON over HTTP, Authorization: Bearer <JWT>
                                   ▼
                    ┌──────────────────────────────┐
  curl / validate ► │ backend/   (Axum :8080)      │
  api.http          │  auth/  login + 2FA + JWT    │
                    │  tasks/ CRUD, assign, my     │
                    │  users/ seed/ dev/           │
                    │  extractors: AuthUser,       │
                    │              AdminUser       │
                    └──────┬───────────────┬───────┘
                           │ SQLx          │ redis-rs (or in-memory fallback)
                           ▼               ▼
                 ┌────────────────┐  ┌──────────────┐
                 │ PostgreSQL 16  │  │ Redis 7      │
                 │ users, tasks,  │  │ tasks:my:{id}│
                 │ login_challenges│ │ TTL 60s      │
                 │ email_logs     │  └──────────────┘
                 └────────────────┘
                 (both via docker-compose.yml)
```

Email is simulated: the dev `EmailSender` writes each message to the backend
log **and** to the `email_logs` table, readable through
`GET /dev/email-logs/latest` (development only). This stands in for a real
inbox so the 2FA flow can be validated locally without SMTP.

## Tech stack

| Layer | Choice |
|---|---|
| HTTP | Axum 0.8, Tokio, tower-http (CORS, request tracing) |
| Database | PostgreSQL 16, SQLx 0.8 (runtime-checked queries, `sqlx migrate`) |
| Cache | Redis 7 (`redis` crate); in-memory fallback when `REDIS_URL` is empty |
| Auth | `argon2` (Argon2id), HMAC-SHA256 hashed 2FA codes, `jsonwebtoken` (HS256) |
| Observability | `tracing` + `tracing-subscriber` (`RUST_LOG`) |
| Frontend | React, Vite, TypeScript, react-router, Vitest |
| Infra | Docker Compose (Postgres + Redis only), Makefile, `scripts/validate.sh` |

## Prerequisites

- **Rust** stable (1.80+) with `cargo` — <https://rustup.rs>
- **Node.js** 20+ and npm
- **Docker** with Compose v2 (or a local PostgreSQL 14+ and optionally Redis)
- **curl** and **jq** (for `scripts/validate.sh`)
- Optional: `sqlx-cli` for running migrations by hand:
  `cargo install sqlx-cli --no-default-features --features rustls,postgres`

## Quick start

```bash
# 1. Infrastructure (Postgres :5432 + Redis :6379)
docker compose up -d              # or: make up

# 2. Backend (terminal 1) — runs migrations automatically on startup
cp backend/.env.example backend/.env
cd backend && cargo run           # or: make backend   → http://localhost:8080

# 3. Frontend (terminal 2)
cp frontend/.env.example frontend/.env
cd frontend && npm install && npm run dev   # or: make frontend → http://localhost:5173

# 4. Validate the full workflow end-to-end (terminal 3)
./scripts/validate.sh             # or: make validate
```

Only Postgres and Redis run in containers; the API and the frontend run
natively for a fast edit/compile loop.

**Without Docker:** point `DATABASE_URL` in `backend/.env` at any local
PostgreSQL (create the database first, e.g. `createdb taskapp`). Redis is
optional — set `REDIS_URL=` (empty) to use the in-memory cache
(see [limitations](#caching)).

## Backend setup

```bash
cd backend
cp .env.example .env         # then review the values
```

Key variables (full documentation in `backend/.env.example`):

| Variable | Default | Purpose |
|---|---|---|
| `DATABASE_URL` | `postgres://postgres:postgres@localhost:5432/taskapp` | PostgreSQL connection |
| `REDIS_URL` | `redis://127.0.0.1:6379` | Cache; empty → in-memory fallback |
| `JWT_SECRET` | placeholder | HS256 key + HMAC key for 2FA codes; **≥ 32 chars, change it** |
| `JWT_TTL_MINUTES` | `60` | Access-token lifetime |
| `TWO_FACTOR_TTL_SECONDS` | `300` | 2FA code lifetime (5 min) |
| `TWO_FACTOR_MAX_ATTEMPTS` | `5` | Failed attempts before a challenge is locked |
| `CACHE_TTL_SECONDS` | `60` | view-my-tasks cache TTL |
| `APP_ENV` | `development` | Environment name |
| `ENABLE_DEV_ENDPOINTS` | `true` | Mounts `/seed/*` and `/dev/*` (only honoured when `APP_ENV=development`) |
| `BIND_ADDR` | `0.0.0.0:8080` | Listen address |
| `CORS_ORIGIN` | `http://localhost:5173` | Allowed browser origin(s), comma-separated |
| `RUST_LOG` | `info,task_api=debug,tower_http=info` | Log filter |

### Migrations

Migrations live in `backend/migrations/` and are applied **automatically on
startup** (`sqlx::migrate!("./migrations")`). To run them manually:

```bash
cd backend
sqlx migrate run             # or: make migrate   (needs sqlx-cli, reads DATABASE_URL from .env)
sqlx migrate info            # show applied / pending migrations
```

### Run

```bash
cd backend
cargo run                    # or: make backend
curl http://localhost:8080/health   # → {"status":"ok"}
```

## Frontend setup

```bash
cd frontend
cp .env.example .env         # VITE_API_URL=http://localhost:8080
npm install
npm run dev                  # http://localhost:5173
npm run build                # production build into dist/
```

The backend's `CORS_ORIGIN` must match the frontend origin
(`http://localhost:5173` by default).

## Seeding

```bash
curl -X POST http://localhost:8080/seed/users | jq
```

Idempotent: creates — or resets the password/role of — the two users:

| User | Email | Password | Role |
|---|---|---|---|
| Admin | `admin@example.com` | `Admin@12345` | admin |
| James Bond | `jamesbond@example.com` | `Bond@007007` | staff |

`/seed/users` and `/dev/email-logs/latest` exist only when dev endpoints are
enabled (`APP_ENV=development` and `ENABLE_DEV_ENDPOINTS=true`).

## Validating the required workflow

> Tasks accumulate across runs. "Exactly 3 tasks for James" holds on a
> **fresh database**. Reset with `make db-reset`
> (`docker compose down -v && docker compose up -d`) or
> `dropdb taskapp && createdb taskapp`, then restart the backend.

### (a) Automated script

```bash
./scripts/validate.sh                         # API_URL defaults to http://localhost:8080
API_URL=http://localhost:8080 ./scripts/validate.sh
```

The script runs, with numbered headers and pretty-printed JSON:

| Step | Request | Assertion |
|---|---|---|
| 0 | `GET /health` | 200 |
| 1 | `POST /seed/users` | 201 |
| 2 | Admin `POST /auth/login` | 200, has `login_challenge_id`, **no** `access_token` |
| 3 | `GET /dev/email-logs/latest?email=admin@example.com` | 6-digit code |
| 4a | `POST /auth/verify-2fa` with a wrong code | **401** |
| 4b | `POST /auth/verify-2fa` with the right code | 200, Admin JWT |
| 4c | Re-use the same code | **401** (single use) |
| 5 | Admin `POST /tasks` × 5 (high, medium, low, medium, low) | 201 each |
| 6 | Admin `POST /tasks/assign` (first 3: high, medium, low) → James | 200, 3 tasks |
| 7 | James login → email code → verify | 200, staff JWT |
| 8 | James `POST /tasks` | **403** |
| 9 | James `GET /tasks/view-my-tasks` | `total_assigned_tasks = 3` (warns otherwise), `cache.hit = false` |
| 10 | James `GET /tasks/view-my-tasks` again | `cache.hit = true`; prints final response |

The script exits non-zero on the first failed assertion.

### (b) Manual curl walk-through

```bash
API=http://localhost:8080

# 1. Seed
curl -s -X POST $API/seed/users | jq

# 2. Admin login → login_challenge_id (no JWT)
ADMIN_CHALLENGE=$(curl -s -X POST $API/auth/login -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"Admin@12345"}' | tee /dev/stderr | jq -r .login_challenge_id)

# 3. Read the code from the dev mailbox
ADMIN_CODE=$(curl -s "$API/dev/email-logs/latest?email=admin@example.com" | tee /dev/stderr | jq -r .code)

# 4. Verify → Admin JWT
ADMIN_TOKEN=$(curl -s -X POST $API/auth/verify-2fa -H 'Content-Type: application/json' \
  -d "{\"login_challenge_id\":\"$ADMIN_CHALLENGE\",\"code\":\"$ADMIN_CODE\"}" | jq -r .access_token)

# 5. Create 5 tasks
for spec in "Prepare mission briefing:high" "Inspect Aston Martin DB5:medium" \
            "Collect gadgets from Q:low" "Review MI6 budget:medium" "Archive old case files:low"; do
  curl -s -X POST $API/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
    -d "{\"title\":\"${spec%%:*}\",\"priority\":\"${spec##*:}\"}" | jq -c '{id,title,priority}'
done

# 6. Assign 3 of them to James (oldest three: high, medium, low)
IDS=$(curl -s $API/tasks -H "Authorization: Bearer $ADMIN_TOKEN" | jq -c '[.tasks | reverse | .[0:3][] | .id]')
curl -s -X POST $API/tasks/assign -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d "{\"task_ids\":$IDS,\"assignee_email\":\"jamesbond@example.com\"}" | jq

# 7. James login + 2FA
JAMES_CHALLENGE=$(curl -s -X POST $API/auth/login -H 'Content-Type: application/json' \
  -d '{"email":"jamesbond@example.com","password":"Bond@007007"}' | jq -r .login_challenge_id)
JAMES_CODE=$(curl -s "$API/dev/email-logs/latest?email=jamesbond@example.com" | jq -r .code)
JAMES_TOKEN=$(curl -s -X POST $API/auth/verify-2fa -H 'Content-Type: application/json' \
  -d "{\"login_challenge_id\":\"$JAMES_CHALLENGE\",\"code\":\"$JAMES_CODE\"}" | jq -r .access_token)

# 8. James cannot create tasks → 403
curl -s -o /dev/null -w '%{http_code}\n' -X POST $API/tasks \
  -H "Authorization: Bearer $JAMES_TOKEN" -H 'Content-Type: application/json' -d '{"title":"nope"}'

# 9–10. View my tasks twice → cache.hit false, then true
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer $JAMES_TOKEN" | jq '{summary, cache}'
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer $JAMES_TOKEN" | jq
```

`backend/api.http` contains the same requests (plus negative cases) for the
VS Code REST Client or the JetBrains HTTP client.

### (c) Frontend UI

1. Start the backend and frontend, and seed users (step 1 above or run the
   script once on a fresh DB — the script also creates and assigns the tasks).
2. Open <http://localhost:5173>, sign in as `admin@example.com` / `Admin@12345`.
3. The app asks for a 6-digit code. Get it from the backend console log or
   `curl -s "localhost:8080/dev/email-logs/latest?email=admin@example.com" | jq -r .code`.
4. On the Admin screen create 5 tasks, select 3 and assign them to James Bond.
5. Sign out; sign in as `jamesbond@example.com` / `Bond@007007` + code.
6. The "My tasks" screen shows James's 3 tasks (ordered high → low) and the
   cache status of the response. Staff users see no task-creation UI; a
   forced attempt is answered with 403 and shown as an error message.

## API reference

Full contract: [`docs/api-contract.md`](docs/api-contract.md). Errors are always
`{"error":{"code":"...","message":"..."}}`.

| Method | Path | Auth | Description |
|---|---|---|---|
| GET | `/health` | – | Liveness: `{"status":"ok"}` |
| POST | `/seed/users` | – (dev only) | Idempotently create/reset Admin and James Bond |
| GET | `/dev/email-logs/latest?email=` | – (dev only) | Latest simulated email (includes `code`) |
| POST | `/auth/login` | – | Check password, send 2FA code → `login_challenge_id` (no JWT) |
| POST | `/auth/verify-2fa` | – | Exchange challenge + code for a JWT |
| GET | `/auth/me` | any | Current user |
| GET | `/users?role=staff` | admin | List users (optionally by role) |
| POST | `/tasks` | admin | Create task (403 for staff) |
| GET | `/tasks` | admin | List all tasks, newest first |
| PATCH | `/tasks/{id}` | admin | Update title/description/status/priority. `done` only from `in_progress`; unassigned tasks keep their status (409 otherwise) |
| POST | `/tasks/assign` | admin | Assign `task_ids[]` to `assignee_email` |
| GET | `/tasks/view-my-tasks` | any | Caller's assigned tasks + summary + `cache.hit` |

Status codes: 400 validation, 401 missing/invalid/expired token or bad
credentials/code, 403 wrong role, 404 unknown resource, 409 conflict, 500 internal.

## Security

- **Passwords** are hashed with **Argon2id** and a random per-password salt;
  plain passwords are never stored or logged.
- **Login is two-step.** `POST /auth/login` never returns a JWT; it creates a
  `login_challenge` and emails a random **6-digit code**.
- **2FA codes** are stored only as **HMAC-SHA256(code, JWT_SECRET)** and
  compared in constant time. Each code **expires after 5 minutes**, is
  **single use** (`consumed_at`), and a challenge is locked after
  **5 failed attempts**. Wrong / expired / reused codes all return 401.
- **JWT**: HS256, claims `sub`, `email`, `role`, `iat`, `exp`, 60-minute lifetime.
  The secret must be at least 32 characters or the server refuses to start.
- **RBAC via extractors**: `AuthUser` (any valid token → else 401) and
  `AdminUser` (admin role → else 403) are handler arguments, so authorization
  is declared in each handler's signature and cannot be forgotten in the body.
- **Dev endpoints** (`/seed/users`, `/dev/email-logs/latest`) are only mounted
  when `APP_ENV=development` **and** `ENABLE_DEV_ENDPOINTS` is true. Any other
  `APP_ENV` disables them regardless of the flag.
- **CORS** is restricted to `CORS_ORIGIN`; only the needed methods and headers
  are allowed.
- Bad credentials return a generic 401 (`unauthorized`), and the login
  response only shows a masked email (`j***@example.com`).

## Caching

`GET /tasks/view-my-tasks` is cached **per user**:

- **Key:** `tasks:my:{user_id}` — **TTL:** `CACHE_TTL_SECONDS` (default 60 s).
- **Miss:** query Postgres, store the serialized result, respond `cache.hit = false`.
- **Hit:** return the stored result with `cache.hit = true`.
- **Invalidation:**
  - `POST /tasks/assign` → deletes the key of the new assignee **and** of every
    previous assignee of the re-assigned tasks.
  - `PATCH /tasks/{id}` → deletes the key of the task's current assignee.
  - The TTL bounds staleness for anything else.
- **Backend:** Redis when `REDIS_URL` is set. When it is empty, an in-process
  in-memory cache is used instead. **Limitation:** the in-memory cache is not
  shared between multiple API instances and is lost on restart — fine for
  local development, not for horizontal scaling.
- If Redis is configured but unreachable at startup, the server fails fast
  rather than silently degrading.

## Testing

```bash
make test            # backend + frontend
```

**Backend** (`backend/tests/`): integration tests use `#[sqlx::test]`, which
creates a fresh throwaway database **per test** and runs the migrations, then
drives the real router in-process with `tower::ServiceExt::oneshot` (in-memory
cache, deterministic config). Requirements:

```bash
docker compose up -d                       # Postgres must be running
cd backend
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/taskapp   # or rely on backend/.env
cargo test                                 # the DB user needs CREATE DATABASE (postgres does)
```

Coverage includes: login returns a challenge (no JWT); wrong / expired / reused
code and attempt limit → 401; JWT required (401) and admin role required (403);
task create/list/update/assign validation and 404s; view-my-tasks ordering,
`cache.hit` false → true, and invalidation after assign/update; and an
end-to-end test of the full required workflow.

**Frontend** (`frontend/`): `npm test` (Vitest + Testing Library).

**Lint / format:** `make fmt`, `make lint` (`cargo clippy --all-targets -- -D warnings`).

**End-to-end against a running server:** `make validate`.

## Project structure

```
.
├── backend/
│   ├── Cargo.toml
│   ├── .env.example
│   ├── api.http              # REST Client / JetBrains requests for every endpoint
│   ├── migrations/           # SQLx migrations (users, tasks, login_challenges, email_logs)
│   ├── src/
│   │   ├── main.rs           # config → pool → migrate → cache → serve
│   │   ├── lib.rs / app.rs   # router, CORS, tracing layers
│   │   ├── config.rs state.rs error.rs models.rs
│   │   ├── cache.rs          # Cache trait: Redis + in-memory
│   │   ├── email.rs          # EmailSender trait: dev sender (log + email_logs)
│   │   ├── auth/             # password, 2FA, JWT, extractors, handlers
│   │   ├── users/  tasks/  seed/  dev/
│   └── tests/                # #[sqlx::test] integration tests
├── frontend/
│   ├── .env.example
│   └── src/
│       ├── api/              # fetch client + typed endpoint functions
│       ├── auth/             # AuthContext, RequireAuth
│       ├── components/  hooks/  pages/
│       └── test/
├── scripts/validate.sh       # curl + jq walk-through of the required workflow
├── docs/
│   ├── api-contract.md
│   ├── screenshots/
│   └── superpowers/          # design spec + implementation plan
├── docker-compose.yml        # postgres:16 + redis:7
├── Makefile
├── .env.example              # overview of all env vars
├── README.md
└── AI_USAGE.md
```

## Final view-my-tasks response

Second call to `GET /tasks/view-my-tasks` as James Bond on a fresh database
(output of `scripts/validate.sh`):

<!-- FINAL_RESPONSE -->
Captured from the running API (PostgreSQL + Redis) on a fresh database after `scripts/validate.sh`. The first call returned `"cache": {"hit": false}`; this is the second call:

```http
GET /tasks/view-my-tasks
Authorization: Bearer JAMES_BOND_TOKEN
```

```json
{
  "user": {
    "email": "jamesbond@example.com",
    "role": "staff"
  },
  "tasks": [
    {
      "id": "8965a30a-a06e-4316-b37f-66eeb2dc525c",
      "title": "Prepare mission briefing [103112]",
      "description": "Created by validate.sh (task 1 of 5)",
      "status": "todo",
      "priority": "high",
      "assigned_to": "jamesbond@example.com",
      "created_at": "2026-12-02T05:01:12.476570Z",
      "updated_at": "2026-12-02T05:01:12.684103Z"
    },
    {
      "id": "dac17add-1ae7-43fb-b425-e42bbcb11e0b",
      "title": "Inspect Aston Martin DB5 [103112]",
      "description": "Created by validate.sh (task 2 of 5)",
      "status": "todo",
      "priority": "medium",
      "assigned_to": "jamesbond@example.com",
      "created_at": "2026-12-02T05:01:12.517617Z",
      "updated_at": "2026-12-02T05:01:12.684103Z"
    },
    {
      "id": "700fa22a-b46c-479b-8d2a-93407180f903",
      "title": "Collect gadgets from Q [103112]",
      "description": "Created by validate.sh (task 3 of 5)",
      "status": "todo",
      "priority": "low",
      "assigned_to": "jamesbond@example.com",
      "created_at": "2026-12-02T05:01:12.558214Z",
      "updated_at": "2026-12-02T05:01:12.684103Z"
    }
  ],
  "summary": {
    "total_assigned_tasks": 3
  },
  "cache": {
    "hit": true
  }
}
```
<!-- /FINAL_RESPONSE -->

## Screenshots

<!-- SCREENSHOTS -->
| | |
|---|---|
| Login + 2FA code step | ![Login and 2FA](docs/screenshots/01-login-2fa.png) |
| Admin: create & assign tasks | ![Admin screen](docs/screenshots/02-admin.png) |
| James Bond: My tasks (3 tasks) | ![James's tasks](docs/screenshots/03-james-my-tasks.png) |
<!-- /SCREENSHOTS -->

## Trade-offs & limitations

- **Simulated email.** Codes are logged and stored in `email_logs` instead of
  being sent via SMTP. The `EmailSender` trait is the seam for a real provider.
  The dev mailbox stores the message body (including the code), like a real
  inbox would; the `login_challenges` table itself only stores the HMAC.
- **No refresh tokens / logout revocation.** JWTs are stateless and valid until
  `exp` (60 min). The frontend keeps the token in `localStorage` for
  simplicity — an httpOnly cookie would be safer against XSS.
- **In-memory cache fallback** is single-instance only (see [Caching](#caching)).
- **Cache invalidation is explicit**, on the write paths that affect a user's
  list (assign, update). There is no task delete endpoint.
- **Seeding is idempotent, tasks are not.** Re-running the validation script
  adds 5 more tasks and 3 more assignments; reset the DB for the "exactly 3"
  result.
- **Runtime-checked SQL** (`sqlx::query_as` rather than compile-time macros) so
  the project builds without a database; queries are covered by integration tests.
- **No pagination** on task lists — fine for the assignment's scale.
- **Dev convenience endpoints** must stay disabled in production.
