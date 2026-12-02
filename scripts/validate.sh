#!/usr/bin/env bash
# End-to-end validation of the required workflow against a running API.
#
#   ./scripts/validate.sh                     # API at http://localhost:8080
#   API_URL=http://127.0.0.1:9000 ./scripts/validate.sh
#
# Requirements: curl, jq, a running backend with APP_ENV=development and
# ENABLE_DEV_ENDPOINTS=true (for /seed/users and /dev/email-logs/latest).
#
# NOTE: seeding is idempotent but tasks accumulate across runs. "Exactly 3
# tasks for James" holds on a FRESH database. To reset:
#   docker compose down -v && docker compose up -d     (or: make db-reset)
#   # or, with a local Postgres:  dropdb taskapp && createdb taskapp
# then restart the backend (it runs migrations on startup).

set -euo pipefail

API_URL="${API_URL:-http://localhost:8080}"
ADMIN_EMAIL="admin@example.com"
ADMIN_PASSWORD="Admin@12345"
JAMES_EMAIL="jamesbond@example.com"
JAMES_PASSWORD="Bond@007007"

for bin in curl jq; do
  command -v "$bin" >/dev/null 2>&1 || { echo "error: '$bin' is required" >&2; exit 1; }
done

if [[ -t 1 ]]; then
  BOLD=$'\033[1m'; GREEN=$'\033[32m'; RED=$'\033[31m'; YELLOW=$'\033[33m'; RESET=$'\033[0m'
else
  BOLD=""; GREEN=""; RED=""; YELLOW=""; RESET=""
fi

TMP_BODY="$(mktemp)"
trap 'rm -f "$TMP_BODY"' EXIT

STATUS=""
BODY=""

step() { printf '\n%s==> %s%s\n' "$BOLD" "$*" "$RESET"; }
ok()   { printf '%s  OK%s   %s\n' "$GREEN" "$RESET" "$*"; }
warn() { printf '%s  WARN%s %s\n' "$YELLOW" "$RESET" "$*"; }
fail() { printf '%s  FAIL%s %s\n' "$RED" "$RESET" "$*" >&2; exit 1; }
show() { printf '%s\n' "$BODY" | jq . 2>/dev/null || printf '%s\n' "$BODY"; }

# req METHOD PATH [TOKEN] [JSON_BODY]  -> sets STATUS and BODY
req() {
  local method="$1" path="$2" token="${3:-}" data="${4:-}"
  local args=(-sS -o "$TMP_BODY" -w '%{http_code}' -X "$method" "$API_URL$path"
              -H 'Accept: application/json')
  [[ -n "$token" ]] && args+=(-H "Authorization: Bearer $token")
  [[ -n "$data"  ]] && args+=(-H 'Content-Type: application/json' --data "$data")
  STATUS="$(curl "${args[@]}")" || fail "request $method $path failed (is the API running at $API_URL?)"
  BODY="$(cat "$TMP_BODY")"
}

expect_status() {
  local want="$1" what="$2"
  [[ "$STATUS" == "$want" ]] || { show >&2; fail "$what: expected HTTP $want, got $STATUS"; }
  ok "$what -> HTTP $STATUS"
}

login() { # login EMAIL PASSWORD -> sets STATUS and BODY
  local body
  body="$(jq -nc --arg e "$1" --arg p "$2" '{email:$e, password:$p}')"
  req POST /auth/login "" "$body"
}

latest_code() { # latest_code EMAIL -> sets CODE
  req GET "/dev/email-logs/latest?email=$1"
  expect_status 200 "GET /dev/email-logs/latest?email=$1"
  CODE="$(jq -r '.code' <<<"$BODY")"
  [[ "$CODE" =~ ^[0-9]{6}$ ]] || fail "no 6-digit code in email log"
}

verify() { # verify CHALLENGE_ID CODE
  req POST /auth/verify-2fa "" "$(jq -nc --arg c "$1" --arg k "$2" '{login_challenge_id:$c, code:$k}')"
}

echo "${BOLD}Task app validation against $API_URL${RESET}"

# ---------------------------------------------------------------------------
step "0. Health check"
req GET /health
expect_status 200 "GET /health"

# ---------------------------------------------------------------------------
step "1. Seed users (Admin + James Bond)"
req POST /seed/users
[[ "$STATUS" == "201" || "$STATUS" == "200" ]] || { show; fail "seed failed: HTTP $STATUS"; }
ok "POST /seed/users -> HTTP $STATUS"
show

# ---------------------------------------------------------------------------
step "2. Admin login -> must return login_challenge_id, NOT a JWT"
login "$ADMIN_EMAIL" "$ADMIN_PASSWORD"
expect_status 200 "POST /auth/login (admin)"
show
jq -e 'has("access_token") | not' <<<"$BODY" >/dev/null || fail "login response contains access_token"
ADMIN_CHALLENGE="$(jq -r '.login_challenge_id // empty' <<<"$BODY")"
[[ -n "$ADMIN_CHALLENGE" ]] || fail "login response has no login_challenge_id"
ok "no access_token; login_challenge_id=$ADMIN_CHALLENGE"

# ---------------------------------------------------------------------------
step "3. Fetch admin's verification code from the dev email log"
latest_code "$ADMIN_EMAIL"
show
ADMIN_CODE="$CODE"
ok "code=$ADMIN_CODE"

# ---------------------------------------------------------------------------
step "4a. Negative check: verify with a WRONG code -> 401"
WRONG_CODE="000000"; [[ "$ADMIN_CODE" == "$WRONG_CODE" ]] && WRONG_CODE="111111"
verify "$ADMIN_CHALLENGE" "$WRONG_CODE"
expect_status 401 "POST /auth/verify-2fa (wrong code)"
show

step "4b. Verify with the correct code -> Admin JWT"
verify "$ADMIN_CHALLENGE" "$ADMIN_CODE"
expect_status 200 "POST /auth/verify-2fa (admin)"
ADMIN_TOKEN="$(jq -r '.access_token' <<<"$BODY")"
jq '.access_token |= (.[0:24] + "...")' <<<"$BODY"
[[ "$(jq -r '.user.role' <<<"$BODY")" == "admin" ]] || fail "expected role admin"
ok "got admin JWT"

step "4c. Negative check: re-use the same (already used) code -> 401"
verify "$ADMIN_CHALLENGE" "$ADMIN_CODE"
expect_status 401 "POST /auth/verify-2fa (reused code)"
show

# ---------------------------------------------------------------------------
step "5. Admin creates exactly 5 tasks"
RUN_TAG="$(date +%H%M%S)"
TITLES=("Prepare mission briefing" "Inspect Aston Martin DB5" "Collect gadgets from Q" "Review MI6 budget" "Archive old case files")
PRIORITIES=(high medium low medium low)
TASK_IDS=()
for i in "${!TITLES[@]}"; do
  payload="$(jq -nc \
    --arg t "${TITLES[$i]} [$RUN_TAG]" \
    --arg d "Created by validate.sh (task $((i + 1)) of 5)" \
    --arg p "${PRIORITIES[$i]}" \
    '{title:$t, description:$d, priority:$p, status:"todo"}')"
  req POST /tasks "$ADMIN_TOKEN" "$payload"
  expect_status 201 "POST /tasks #$((i + 1)) (${PRIORITIES[$i]})"
  TASK_IDS+=("$(jq -r '.id' <<<"$BODY")")
done
ok "created task ids: ${TASK_IDS[*]}"

# ---------------------------------------------------------------------------
step "6. Admin assigns exactly 3 tasks (high, medium, low) to James Bond"
ASSIGN_IDS_JSON="$(printf '%s\n' "${TASK_IDS[@]:0:3}" | jq -R . | jq -sc .)"
req POST /tasks/assign "$ADMIN_TOKEN" \
  "$(jq -nc --argjson ids "$ASSIGN_IDS_JSON" --arg e "$JAMES_EMAIL" '{task_ids:$ids, assignee_email:$e}')"
expect_status 200 "POST /tasks/assign"
jq '{assigned_to, tasks: [.tasks[] | {title, priority, assigned_to}]}' <<<"$BODY"
[[ "$(jq '.tasks | length' <<<"$BODY")" == "3" ]] || fail "expected 3 assigned tasks in response"

# ---------------------------------------------------------------------------
step "7. James Bond login + 2FA -> James JWT"
login "$JAMES_EMAIL" "$JAMES_PASSWORD"
expect_status 200 "POST /auth/login (james)"
jq -e 'has("access_token") | not' <<<"$BODY" >/dev/null || fail "login response contains access_token"
JAMES_CHALLENGE="$(jq -r '.login_challenge_id' <<<"$BODY")"
latest_code "$JAMES_EMAIL"
verify "$JAMES_CHALLENGE" "$CODE"
expect_status 200 "POST /auth/verify-2fa (james)"
JAMES_TOKEN="$(jq -r '.access_token' <<<"$BODY")"
[[ "$(jq -r '.user.role' <<<"$BODY")" == "staff" ]] || fail "expected role staff"
ok "got James JWT (role=staff)"

# ---------------------------------------------------------------------------
step "8. James tries to create a task -> 403 Forbidden"
req POST /tasks "$JAMES_TOKEN" '{"title":"Unauthorized task by James"}'
expect_status 403 "POST /tasks as James"
show

# ---------------------------------------------------------------------------
step "9. GET /tasks/view-my-tasks (1st call) -> cache.hit = false"
req GET /tasks/view-my-tasks "$JAMES_TOKEN"
expect_status 200 "GET /tasks/view-my-tasks (1st)"
show
TOTAL="$(jq -r '.summary.total_assigned_tasks' <<<"$BODY")"
if [[ "$TOTAL" == "3" ]]; then
  ok "summary.total_assigned_tasks = 3"
else
  warn "summary.total_assigned_tasks = $TOTAL (expected 3). Tasks accumulate across runs;"
  warn "reset the DB for a clean result: make db-reset (docker compose down -v && docker compose up -d)"
fi
[[ "$(jq -r '.cache.hit' <<<"$BODY")" == "false" ]] || fail "expected cache.hit=false on first call"
ok "cache.hit = false"

# ---------------------------------------------------------------------------
step "10. GET /tasks/view-my-tasks (2nd call) -> cache.hit = true"
req GET /tasks/view-my-tasks "$JAMES_TOKEN"
expect_status 200 "GET /tasks/view-my-tasks (2nd)"
[[ "$(jq -r '.cache.hit' <<<"$BODY")" == "true" ]] || { show; fail "expected cache.hit=true on second call"; }
ok "cache.hit = true"

# ---------------------------------------------------------------------------
step "Final GET /tasks/view-my-tasks response"
show

printf '\n%sAll checks passed.%s\n' "$GREEN$BOLD" "$RESET"
