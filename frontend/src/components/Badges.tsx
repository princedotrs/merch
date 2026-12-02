import type { TaskPriority, TaskStatus } from '../api/types';

const STATUS_LABEL: Record<TaskStatus, string> = {
  todo: 'To do',
  in_progress: 'In progress',
  done: 'Done',
};

export function statusLabel(s: TaskStatus): string {
  return STATUS_LABEL[s] ?? s;
}

export function StatusBadge({ status }: { status: TaskStatus }) {
  return <span className={`badge status-${status}`}>{statusLabel(status)}</span>;
}

export function PriorityBadge({ priority }: { priority: TaskPriority }) {
  return (
    <span className={`badge priority-${priority}`} title={`Priority: ${priority}`}>
      {priority.charAt(0).toUpperCase() + priority.slice(1)} priority
    </span>
  );
}

export function CacheBadge({ hit }: { hit: boolean }) {
  return (
    <span
      className={`badge cache-badge ${hit ? 'cache-hit' : 'cache-miss'}`}
      data-testid="cache-badge"
      title={`cache.hit = ${hit}`}
    >
      {hit ? '⚡ Served from cache' : '🗄 Loaded from database'}
      <code className="cache-flag">hit={String(hit)}</code>
    </span>
  );
}
