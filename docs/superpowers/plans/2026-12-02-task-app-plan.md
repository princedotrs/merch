# Implementation Plan — Task Management App

Spec: `docs/superpowers/specs/2026-12-02-task-app-design.md`
Contract: `docs/api-contract.md`

## Phase 0 — Foundation (sequential, lead)

Fixes every shared interface so Phase 1 tracks can run in parallel without
editing the same files.

- [x] Spec, API contract, plan
- [x] `backend/Cargo.toml`, `main.rs`, `lib.rs`, `app.rs`, `config.rs`, `state.rs`, `error.rs`, `models.rs`
- [x] `cache.rs` (trait + Redis + in-memory), `email.rs` (trait + dev sender)
- [x] `auth/jwt.rs`, `auth/extractors.rs` (`AuthUser`, `AdminUser`)
- [x] Migration `0001_init.sql`
- [x] Module router stubs: `auth`, `users`, `tasks`, `seed`, `dev`
- [x] `tests/common/mod.rs` (test app builder, request helpers, user/token fixtures)
- [x] `cargo build` green

## Phase 1 — Parallel tracks

Each track owns its files exclusively.

| Track | Owner | Files | Done when |
|---|---|---|---|
| A. Auth & 2FA | agent | `src/auth/{mod,handlers,service,password,two_factor}.rs`, `src/users/`, `src/seed/`, `src/dev/`, `tests/auth_tests.rs` | login → challenge (no JWT); verify → JWT; wrong/expired/reused/too-many-attempts rejected; seed idempotent; tests pass |
| B. Tasks & cache | agent | `src/tasks/*`, `tests/tasks_tests.rs` | create/list/update/assign admin-only; view-my-tasks with cache hit false→true; invalidation on assign/update; tests pass |
| C. Frontend | agent | `frontend/**` | Login + 2FA, Admin screen, Staff screen, loading/error/empty/success states, 403 message; `npm run build` + vitest pass |
| D. Infra & docs | agent | `docker-compose.yml`, `.env.example`, `backend/.env.example`, `frontend/.env.example`, `scripts/validate.sh`, `backend/api.http`, `Makefile`, `.gitignore`, `README.md`, `AI_USAGE.md` | docs cover setup/migrate/run/seed/validate/test; script runs the full flow with curl + jq |

## Phase 2 — Integration (lead)

- [x] End-to-end workflow test `tests/workflow_test.rs` (the exact 11-step flow)
- [x] `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`
- [x] Run API + frontend, run `scripts/validate.sh`, paste final response into README
- [x] Frontend walk-through in a browser + screenshots in `docs/screenshots/`
- [x] Code review pass, fix findings
