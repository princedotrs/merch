import type { MyTaskDto } from '../api/types';
import { PriorityBadge, StatusBadge } from './Badges';

export function TaskCard({ task }: { task: MyTaskDto }) {
  return (
    <article className="task-card" data-testid="task-card">
      <header className="task-card-head">
        <h3 className="task-title">{task.title}</h3>
        <div className="badges">
          <PriorityBadge priority={task.priority} />
          <StatusBadge status={task.status} />
        </div>
      </header>
      {task.description ? (
        <p className="task-desc">{task.description}</p>
      ) : (
        <p className="task-desc muted">No description</p>
      )}
      <footer className="task-meta">
        <span>Assigned to: {task.assigned_to ?? 'Unassigned'}</span>
        <span>Created {formatDate(task.created_at)}</span>
      </footer>
    </article>
  );
}

export function TaskList({ tasks }: { tasks: MyTaskDto[] }) {
  return (
    <div className="task-list">
      {tasks.map((t) => (
        <TaskCard key={t.id} task={t} />
      ))}
    </div>
  );
}

export function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString();
}
