import { useState } from 'react';
import * as tasksApi from '../api/tasks';
import { errorMessage, isApiError } from '../api/client';
import type { CreateTaskRequest } from '../api/types';
import { useAuth } from '../auth/AuthContext';
import { useAsync } from '../hooks/useAsync';
import { Alert } from '../components/Alert';
import { CacheBadge } from '../components/Badges';
import { CreateTaskForm } from '../components/CreateTaskForm';
import { EmptyState } from '../components/EmptyState';
import { Spinner } from '../components/Spinner';
import { TaskList } from '../components/TaskCard';

type Notice = { kind: 'success' | 'error'; text: string } | null;

export function MyTasksPage() {
  const { user } = useAuth();
  const { data, error, loading, reload } = useAsync(tasksApi.viewMyTasks);
  const [tryNotice, setTryNotice] = useState<Notice>(null);

  async function tryCreate(body: CreateTaskRequest): Promise<boolean> {
    setTryNotice(null);
    try {
      const task = await tasksApi.createTask(body);
      setTryNotice({ kind: 'success', text: `Task created: "${task.title}" (you have admin rights).` });
      return true;
    } catch (e) {
      if (isApiError(e) && e.status === 403) {
        setTryNotice({ kind: 'error', text: 'Access denied: only admins can create tasks (403 Forbidden)' });
      } else {
        setTryNotice({ kind: 'error', text: errorMessage(e) });
      }
      return false;
    }
  }

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>My Tasks</h1>
          <p className="muted">
            Tasks assigned to {data?.user.email ?? user?.email} via <code>GET /tasks/view-my-tasks</code>
          </p>
        </div>
        <button type="button" className="btn" onClick={() => void reload()} disabled={loading}>
          {loading ? 'Refreshing…' : 'Refresh'}
        </button>
      </div>

      {data && (
        <div className="summary-bar">
          <span className="summary-total">
            Total assigned: <strong data-testid="summary-total">{data.summary.total_assigned_tasks}</strong>
          </span>
          <CacheBadge hit={data.cache.hit} />
        </div>
      )}

      {error != null && (
        <Alert kind="error">Could not load your tasks: {errorMessage(error)}</Alert>
      )}

      {loading && !data ? (
        <Spinner label="Loading your tasks…" />
      ) : data && data.tasks.length === 0 ? (
        <EmptyState title="No tasks assigned to you yet">
          Ask an admin to assign tasks to you, then press Refresh.
        </EmptyState>
      ) : data ? (
        <TaskList tasks={data.tasks} />
      ) : null}

      <section className="card try-card">
        <h2>Try to create a task</h2>
        <p className="muted small">
          Calls <code>POST /tasks</code> with your token. Only admins are allowed; staff users receive
          <code>403 Forbidden</code>.
        </p>
        {tryNotice && (
          <Alert kind={tryNotice.kind} onClose={() => setTryNotice(null)}>
            {tryNotice.text}
          </Alert>
        )}
        <CreateTaskForm onSubmit={tryCreate} submitLabel="Try to create task" compact />
      </section>
    </div>
  );
}
