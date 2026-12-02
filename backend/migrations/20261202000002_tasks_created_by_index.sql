-- Supports looking up tasks by creator once several admins create tasks
-- (and speeds up the users → tasks foreign-key check on user deletes).
CREATE INDEX idx_tasks_created_by ON tasks (created_by_id);
