# Task Management App — Design Spec

Date: 2026-12-02

## Goal

A small full-stack task manager: Rust API (auth + email 2FA + JWT + RBAC + per-user
cache) and a React frontend that consumes it. The core validation is
`GET /tasks/view-my-tasks` for James Bond returning exactly 3 tasks, first with
`cache.hit=false`, then `cache.hit=true`.

## Monorepo layout

```
merch/
├── backend/            Rust (Axum 0.8, SQLx 0.8/Postgres, Redis, JWT, Argon2)
│   ├── migrations/     sqlx migrations
│   ├── src/
│   │   ├── main.rs     binary: config → pool → migrate → state → serve
│   │   ├── lib.rs      library root (used by integration tests)
│   │   ├── app.rs      router composition, CORS, tracing
│   │   ├── config.rs   env config
│   │   ├── state.rs    AppState (pool, cache, email sender, config)
│   │   ├── error.rs    AppError → JSON error responses
│   │   ├── models.rs   User, Task, Role, TaskStatus, TaskPriority
│   │   ├── cache.rs    Cache trait + Redis + in-memory implementations
│   │   ├── email.rs    EmailSender trait + dev sender (console + email_logs table)
│   │   ├── auth/       jwt, extractors, password, login + 2FA
│   │   ├── users/      list users (admin)
│   │   ├── tasks/      create, list, update, assign, view-my-tasks (+cache)
│   │   ├── seed/       POST /seed/users (dev only)
│   │   └── dev/        GET /dev/email-logs/latest (dev only)
│   └── tests/          integration tests (#[sqlx::test], fresh DB per test)
├── frontend/           React + Vite + TypeScript
├── scripts/validate.sh curl walk-through of the required workflow
├── docker-compose.yml  postgres + redis
├── README.md, AI_USAGE.md, .env.example
└── docs/               this spec, the plan, the API contract
```

## Key decisions

| Area | Decision | Why |
|---|---|---|
| Web framework | Axum 0.8 + Tokio | Idiomatic, tower middleware, easy in-process testing |
| DB | PostgreSQL via SQLx 0.8, runtime-checked queries, `sqlx migrate` | Preferred DB; no DATABASE_URL needed at compile time |
| Passwords | Argon2id (`argon2` crate, random salt) | Required |
| 2FA codes | 6-digit random code; stored as HMAC-SHA256(code, JWT_SECRET) | Never stored in plain text; constant-time compare |
| 2FA rules | TTL 5 min, single use (`consumed_at`), max 5 failed attempts | Spec |
| Email | `EmailSender` trait; dev impl logs to console and inserts into `email_logs` | Local validation without SMTP |
| JWT | HS256, claims `sub, email, role, iat, exp`, 60 min | Required |
| RBAC | `AuthUser` / `AdminUser` extractors; 401 missing/invalid token, 403 wrong role | Clear, testable |
| Cache | `Cache` trait. Redis when `REDIS_URL` set, else in-memory (documented limitation). Key `tasks:my:{user_id}`, TTL 60 s | Redis preferred |
| Invalidation | On assign: new assignee + previous assignees. On update: current + previous assignee | Spec |
| Errors | `{"error":{"code":"forbidden","message":"..."}}` | Consistent for FE |
| Frontend | React + Vite + TS, react-router, fetch wrapper in `src/api/`, AuthContext with JWT in localStorage | Simple, clean separation |
| Tests | `#[sqlx::test]` integration tests using `tower::ServiceExt::oneshot`, in-memory cache | Real DB, fast, isolated |

## Data model

- **users**: id, full_name, email (unique), hashed_password, role (`admin`|`staff`), created_at, updated_at
- **tasks**: id, title, description, status (`todo`|`in_progress`|`done`), priority (`low`|`medium`|`high`), created_by_id → users, assigned_to_id → users (nullable), created_at, updated_at
- **login_challenges**: id, user_id, code_hash, expires_at, consumed_at, failed_attempts, created_at
- **email_logs**: id, recipient, subject, body, created_at (dev mailbox — body contains the code, like a real inbox would)

## Out of scope

Refresh tokens, password reset, real SMTP, deployment, OpenAPI generation
(a curl script and `api.http` cover manual validation instead).
