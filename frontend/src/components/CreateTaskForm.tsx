import { useState } from 'react';
import type { FormEvent } from 'react';
import type { CreateTaskRequest, TaskPriority, TaskStatus } from '../api/types';
import { TASK_PRIORITIES, TASK_STATUSES } from '../api/types';
import { statusLabel } from './Badges';

interface Props {
  onSubmit: (body: CreateTaskRequest) => Promise<boolean>;
  submitLabel?: string;
  compact?: boolean;
}

/** Controlled form for POST /tasks. `onSubmit` returns true on success to reset the form. */
export function CreateTaskForm({ onSubmit, submitLabel = 'Create task', compact = false }: Props) {
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [priority, setPriority] = useState<TaskPriority>('medium');
  const [status, setStatus] = useState<TaskStatus>('todo');
  const [submitting, setSubmitting] = useState(false);

  async function handle(e: FormEvent) {
    e.preventDefault();
    setSubmitting(true);
    try {
      const ok = await onSubmit({ title: title.trim(), description: description.trim(), priority, status });
      if (ok) {
        setTitle('');
        setDescription('');
        setPriority('medium');
        setStatus('todo');
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form className={`form ${compact ? 'form-compact' : ''}`} onSubmit={handle}>
      <label className="field">
        <span>Title</span>
        <input
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          maxLength={200}
          placeholder="e.g. Prepare quarterly report"
          required
        />
      </label>
      {!compact && (
        <label className="field">
          <span>Description</span>
          <textarea
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            rows={3}
            placeholder="Optional details"
          />
        </label>
      )}
      <div className="field-row">
        <label className="field">
          <span>Priority</span>
          <select value={priority} onChange={(e) => setPriority(e.target.value as TaskPriority)}>
            {TASK_PRIORITIES.map((p) => (
              <option key={p} value={p}>{p}</option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>Status</span>
          <select value={status} onChange={(e) => setStatus(e.target.value as TaskStatus)}>
            {TASK_STATUSES.map((s) => (
              <option key={s} value={s}>{statusLabel(s)}</option>
            ))}
          </select>
        </label>
      </div>
      <button className="btn btn-primary" type="submit" disabled={submitting}>
        {submitting ? 'Saving…' : submitLabel}
      </button>
    </form>
  );
}
