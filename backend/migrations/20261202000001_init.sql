-- Users, tasks, 2FA login challenges and the development email log.

CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    full_name       TEXT        NOT NULL,
    email           TEXT        NOT NULL UNIQUE,
    hashed_password TEXT        NOT NULL,
    role            TEXT        NOT NULL CHECK (role IN ('admin', 'staff')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE tasks (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title          TEXT        NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    description    TEXT        NOT NULL DEFAULT '',
    status         TEXT        NOT NULL DEFAULT 'todo'
                               CHECK (status IN ('todo', 'in_progress', 'done')),
    priority       TEXT        NOT NULL DEFAULT 'medium'
                               CHECK (priority IN ('low', 'medium', 'high')),
    created_by_id  UUID        NOT NULL REFERENCES users (id),
    assigned_to_id UUID        REFERENCES users (id) ON DELETE SET NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_tasks_assigned_to ON tasks (assigned_to_id);

-- The one-time code is stored only as an HMAC-SHA256 hash.
CREATE TABLE login_challenges (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code_hash       TEXT        NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    consumed_at     TIMESTAMPTZ,
    failed_attempts INT         NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_login_challenges_user ON login_challenges (user_id);

-- Development mailbox: every "sent" email is recorded here (and logged to console).
CREATE TABLE email_logs (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    recipient  TEXT        NOT NULL,
    subject    TEXT        NOT NULL,
    body       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_email_logs_recipient_created ON email_logs (recipient, created_at DESC);
