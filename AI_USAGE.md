# AI Usage

This document states honestly how AI was used to build this submission, what
was checked by a human, and how each part can be explained.

## Tool

- **Claude Code** (Anthropic's CLI coding agent), running a **Claude Opus** model.
- Used inside the repository with file read/write and shell access (cargo, npm,
  docker, curl). No other AI tools were used.
  <!-- TODO(candidate): correct this if you also used other tools (Copilot, ChatGPT, ...). -->

## Workflow: plan first, then parallel sub-agents

1. **Spec** — the assignment brief was turned into a design spec
   (`docs/superpowers/specs/2026-12-02-task-app-design.md`): monorepo layout,
   key technical decisions (Axum, SQLx, Argon2id, HMAC-hashed 2FA codes, JWT,
   RBAC extractors, Redis cache with in-memory fallback) and the data model.
2. **API contract** — `docs/api-contract.md` fixed every route, request/response
   shape and error format *before* any code was written, so the backend and
   frontend could be built independently against the same contract.
3. **Plan** — `docs/superpowers/plans/2026-12-02-task-app-plan.md` split the work
   into a sequential foundation phase and parallel tracks with exclusive file
   ownership (so agents never edited the same files).
4. **Foundation** (single agent) — Cargo setup, config, state, error type,
   models, cache and email traits, JWT + extractors, the migration, router
   stubs, and the shared integration-test harness.
5. **Parallel tracks** (one sub-agent each):
   - **A. Auth & 2FA** — login, code generation/hashing, verification rules,
     seed, dev email endpoint, auth tests.
   - **B. Tasks & cache** — task CRUD/assign, view-my-tasks, cache + invalidation, tests.
   - **C. Frontend** — React/Vite app: login + 2FA, Admin screen, Staff screen.
   - **D. Infra & docs** — docker-compose, env examples, `validate.sh`,
     `api.http`, Makefile, README, this file.
6. **Integration + review** — end-to-end workflow test, fmt/clippy/tests,
   running `scripts/validate.sh` against the real stack, browser walk-through,
   screenshots, and a code-review pass with fixes.

## What AI generated

Essentially all first drafts were AI-generated from the spec/contract:

- Backend source (`backend/src/**`), migrations and integration tests.
- Frontend source (`frontend/src/**`) and its tests.
- Infrastructure and tooling: `docker-compose.yml`, `.env.example` files,
  `Makefile`, `.gitignore`, `scripts/validate.sh`, `backend/api.http`.
- Documentation: the spec, plan, API contract, `README.md` and this file
  (the sections marked `TODO(candidate)` are left for the human author).

## What was reviewed / changed manually

> **TODO(candidate):** replace this list with the changes *you* actually made
> or decisions *you* actually reviewed. Do not keep any item that is not true.

- added indexing to tasks table created_by_id too as in future it would be faster to access incase there are multiple admins creating listing the task
- task status update was not available in the UI added UI changes to support to update task status
- task in todo status were allowd to update the status to done directly - reviewed and added checks so that task status need to go through in_progress to done
- task status update were allowed to the task that isn't even assignes added gate/check to only allow task status update if the task is assigned
- tested BE and FE end to end.
 - unit test
 - integration test
 - end to end test


## How correctness was verified

- **Backend integration tests** (`cd backend && cargo test`): each test runs on
  a fresh Postgres database via `#[sqlx::test]` and calls the real router
  in-process. They cover the 2FA rules (no JWT from login; wrong / expired /
  reused code and attempt limit → 401), RBAC (401 without token, 403 for staff
  on admin routes), task validation and 404s, ordering, cache hit/miss and
  invalidation, plus one test of the complete required workflow.
- **Static checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `npm run build` (TypeScript type-check), `npm test` (Vitest).
- **End-to-end script:** `scripts/validate.sh` against the running stack
  (Postgres + Redis in Docker) on a fresh database; its final output is pasted
  into the README.
- **Manual UI walk-through:** login + 2FA as Admin, create 5 tasks, assign 3 to
  James, log in as James, see exactly his 3 tasks; screenshots in
  `docs/screenshots/`.
- Manually tst

