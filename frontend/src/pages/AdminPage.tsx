import { useEffect, useState } from 'react';
import * as tasksApi from '../api/tasks';
import * as usersApi from '../api/users';
import { errorMessage } from '../api/client';
import type { CreateTaskRequest, TaskDto, TaskStatus, UserDto } from '../api/types';
import { statusLabel } from '../components/Badges';
import { useAsync } from '../hooks/useAsync';
import { Alert } from '../components/Alert';
import { CreateTaskForm } from '../components/CreateTaskForm';
import { EmptyState } from '../components/EmptyState';
import { Spinner } from '../components/Spinner';
import { TaskTable } from '../components/TaskTable';

const DEFAULT_ASSIGNEE = 'jamesbond@example.com';

type Notice = { kind: 'success' | 'error'; text: string } | null;

function pickDefaultAssignee(users: UserDto[]): string {
  return (
    users.find((u) => u.email === DEFAULT_ASSIGNEE)?.email ??
    users.find((u) => u.full_name === 'James Bond')?.email ??
    users[0]?.email ??
    ''
  );
}

export function AdminPage() {
  const tasksState = useAsync(tasksApi.listTasks);
  const staffState = useAsync(() => usersApi.listUsers('staff'));

  const [tasks, setTasks] = useState<TaskDto[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [assignee, setAssignee] = useState('');
  const [assigning, setAssigning] = useState(false);
  const [createNotice, setCreateNotice] = useState<Notice>(null);
  const [assignNotice, setAssignNotice] = useState<Notice>(null);
  const [statusNotice, setStatusNotice] = useState<Notice>(null);
  const [updatingIds, setUpdatingIds] = useState<Set<string>>(new Set());

  useEffect(() => {
    if (tasksState.data) setTasks(tasksState.data.tasks);
  }, [tasksState.data]);

  const staff = staffState.data?.users ?? [];
  useEffect(() => {
    if (!assignee && staff.length > 0) setAssignee(pickDefaultAssignee(staff));
  }, [staff, assignee]);

  async function handleCreate(body: CreateTaskRequest): Promise<boolean> {
    setCreateNotice(null);
    try {
      const task = await tasksApi.createTask(body);
      setTasks((prev) => [task, ...prev]);
      setCreateNotice({ kind: 'success', text: `Task created: "${task.title}"` });
      return true;
    } catch (e) {
      setCreateNotice({ kind: 'error', text: errorMessage(e) });
      return false;
    }
  }

  function toggle(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleAll(checked: boolean) {
    setSelected(checked ? new Set(tasks.map((t) => t.id)) : new Set());
  }

  async function handleAssign() {
    if (selected.size === 0 || !assignee) return;
    setAssigning(true);
    setAssignNotice(null);
    try {
      const res = await tasksApi.assignTasks({ task_ids: [...selected], assignee_email: assignee });
      const updated = new Map(res.tasks.map((t) => [t.id, t]));
      setTasks((prev) => prev.map((t) => updated.get(t.id) ?? t));
      const n = res.tasks.length;
      setAssignNotice({
        kind: 'success',
        text: `${n} ${n === 1 ? 'task' : 'tasks'} assigned to ${res.assigned_to}`,
      });
      setSelected(new Set());
    } catch (e) {
      setAssignNotice({ kind: 'error', text: errorMessage(e) });
    } finally {
      setAssigning(false);
    }
  }

  async function handleStatusChange(task: TaskDto, status: TaskStatus) {
    if (status === task.status) return;
    setStatusNotice(null);
    setUpdatingIds((prev) => new Set(prev).add(task.id));
    try {
      const updated = await tasksApi.updateTask(task.id, { status });
      setTasks((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
      setStatusNotice({
        kind: 'success',
        text: `"${updated.title}" moved to ${statusLabel(updated.status)}`,
      });
    } catch (e) {
      // e.g. 409 when skipping straight from To do to Done.
      setStatusNotice({ kind: 'error', text: errorMessage(e) });
    } finally {
      setUpdatingIds((prev) => {
        const next = new Set(prev);
        next.delete(task.id);
        return next;
      });
    }
  }

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>Admin</h1>
          <p className="muted">Create tasks, assign them to staff and move them through To do → In progress → Done.</p>
        </div>
      </div>

      <div className="admin-grid">
        <section className="card">
          <h2>Create task</h2>
          {createNotice && (
            <Alert kind={createNotice.kind} onClose={() => setCreateNotice(null)}>
              {createNotice.text}
            </Alert>
          )}
          <CreateTaskForm onSubmit={handleCreate} />
        </section>

        <section className="card">
          <div className="section-head">
            <h2>All tasks</h2>
            <button
              type="button"
              className="btn btn-small"
              onClick={() => void tasksState.reload()}
              disabled={tasksState.loading}
            >
              {tasksState.loading ? 'Refreshing…' : 'Refresh'}
            </button>
          </div>

          <div className="assign-bar">
            <label className="field field-inline">
              <span>Assign to</span>
              {staffState.loading ? (
                <span className="muted small">Loading staff…</span>
              ) : staffState.error != null ? (
                <span className="text-error small">Could not load staff: {errorMessage(staffState.error)}</span>
              ) : staff.length === 0 ? (
                <span className="muted small">No staff users found</span>
              ) : (
                <select value={assignee} onChange={(e) => setAssignee(e.target.value)} aria-label="Assignee">
                  {staff.map((u) => (
                    <option key={u.id} value={u.email}>
                      {u.full_name} ({u.email})
                    </option>
                  ))}
                </select>
              )}
            </label>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void handleAssign()}
              disabled={assigning || selected.size === 0 || !assignee}
            >
              {assigning ? 'Assigning…' : `Assign selected (${selected.size})`}
            </button>
          </div>

          {assignNotice && (
            <Alert kind={assignNotice.kind} onClose={() => setAssignNotice(null)}>
              {assignNotice.text}
            </Alert>
          )}

          {statusNotice && (
            <Alert kind={statusNotice.kind} onClose={() => setStatusNotice(null)}>
              {statusNotice.text}
            </Alert>
          )}

          {tasksState.error != null && (
            <Alert kind="error">Could not load tasks: {errorMessage(tasksState.error)}</Alert>
          )}

          {tasksState.loading && !tasksState.data ? (
            <Spinner label="Loading tasks…" />
          ) : tasks.length === 0 && tasksState.data ? (
            <EmptyState title="No tasks yet">Create your first task using the form.</EmptyState>
          ) : tasks.length > 0 ? (
            <TaskTable
              tasks={tasks}
              selected={selected}
              onToggle={toggle}
              onToggleAll={toggleAll}
              onStatusChange={(task, status) => void handleStatusChange(task, status)}
              updatingIds={updatingIds}
            />
          ) : null}
        </section>
      </div>
    </div>
  );
}
