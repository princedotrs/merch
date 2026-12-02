# API Contract (source of truth for backend + frontend)

Base URL: `http://localhost:8080`. JSON in/out. Authenticated routes need
`Authorization: Bearer <jwt>`.

## Errors

Every non-2xx response:

```json
{ "error": { "code": "forbidden", "message": "Only admins can create tasks" } }
```

| HTTP | code |
|---|---|
| 400 | `bad_request` (validation) |
| 401 | `unauthorized` (missing/invalid/expired JWT, bad credentials, bad/expired/used 2FA code) |
| 403 | `forbidden` (role not allowed) |
| 404 | `not_found` |
| 409 | `conflict` |
| 500 | `internal_error` |

## Shared shapes

```ts
type Role = "admin" | "staff";
type TaskStatus = "todo" | "in_progress" | "done";
type TaskPriority = "low" | "medium" | "high";

interface UserDto { id: string; full_name: string; email: string; role: Role }

interface TaskDto {
  id: string; title: string; description: string;
  status: TaskStatus; priority: TaskPriority;
  created_by: string;            // creator email
  assigned_to: string | null;    // assignee email
  created_at: string; updated_at: string; // RFC3339
}
```

## Endpoints

### `GET /health` → 200 `{ "status": "ok" }`

### `POST /seed/users` (dev only, idempotent)
Creates or resets Admin and James Bond.
→ 201
```json
{ "users": [
  { "id": "...", "full_name": "Admin", "email": "admin@example.com", "role": "admin" },
  { "id": "...", "full_name": "James Bond", "email": "jamesbond@example.com", "role": "staff" }
], "credentials": [
  { "email": "admin@example.com", "password": "Admin@12345" },
  { "email": "jamesbond@example.com", "password": "Bond@007007" }
] }
```

### `POST /auth/login`
Body `{ "email": string, "password": string }`
→ 200 (no JWT!)
```json
{ "login_challenge_id": "uuid", "expires_at": "RFC3339", "message": "Verification code sent to j***@example.com" }
```
→ 401 bad credentials. 400 if fields empty.

### `GET /dev/email-logs/latest?email=<optional>` (dev only)
→ 200
```json
{ "id": "...", "to": "admin@example.com", "subject": "Your login verification code",
  "body": "Your verification code is: 123456. It expires in 5 minutes.",
  "code": "123456", "created_at": "RFC3339" }
```
→ 404 if none.

### `POST /auth/verify-2fa`
Body `{ "login_challenge_id": "uuid", "code": "123456" }`
→ 200
```json
{ "access_token": "jwt", "token_type": "Bearer", "expires_in": 3600, "user": UserDto }
```
→ 401 wrong / expired / already-used code, or too many attempts. 400 malformed.

### `GET /auth/me` (auth) → 200 `UserDto`

### `GET /users?role=staff` (admin) → 200 `{ "users": UserDto[] }`

### `POST /tasks` (admin)
Body `{ "title": string (1..200), "description"?: string, "priority"?: TaskPriority = "medium", "status"?: TaskStatus = "todo" }`
→ 201 `TaskDto`. → 403 for staff. → 400 empty title.

### `GET /tasks` (admin) → 200 `{ "tasks": TaskDto[] }` (newest first)

### `PATCH /tasks/{id}` (admin)
Body: any of `title, description, status, priority` → 200 `TaskDto`. Invalidates assignee's cache.
Status workflow: a task can become `done` only from `in_progress` (`todo → in_progress → done`).
Status can only change on an **assigned** task (re-sending the current status is a no-op).
→ 409 `conflict` for e.g. `todo → done` or a status change on an unassigned task; nothing in the request is applied. 404 unknown id.

### `POST /tasks/assign` (admin)
Body `{ "task_ids": string[] (non-empty), "assignee_email": string }`
→ 200 `{ "assigned_to": "jamesbond@example.com", "tasks": TaskDto[] }`
→ 404 unknown user or any unknown task id. Invalidates cache of new + previous assignees.

### `GET /tasks/view-my-tasks` (auth, any role)
→ 200
```json
{
  "user": { "email": "jamesbond@example.com", "role": "staff" },
  "tasks": [
    { "id": "...", "title": "...", "description": "...", "status": "todo", "priority": "high",
      "assigned_to": "jamesbond@example.com", "created_at": "...", "updated_at": "..." }
  ],
  "summary": { "total_assigned_tasks": 3 },
  "cache": { "hit": false }
}
```
Tasks ordered by priority (high → low), then created_at. First call per user after
an invalidation → `hit: false`; next → `hit: true`.
