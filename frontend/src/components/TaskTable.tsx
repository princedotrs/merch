import type { TaskDto, TaskStatus } from '../api/types';
import { PriorityBadge, StatusBadge } from './Badges';
import { StatusSelect } from './StatusSelect';

interface Props {
  tasks: TaskDto[];
  selected: Set<string>;
  onToggle: (id: string) => void;
  onToggleAll: (checked: boolean) => void;
  /** When provided, the status column becomes an editable dropdown. */
  onStatusChange?: (task: TaskDto, status: TaskStatus) => void;
  /** Ids of tasks with a status update in flight. */
  updatingIds?: Set<string>;
}

export function TaskTable({ tasks, selected, onToggle, onToggleAll, onStatusChange, updatingIds }: Props) {
  const allChecked = tasks.length > 0 && tasks.every((t) => selected.has(t.id));
  return (
    <div className="table-wrap">
      <table className="task-table">
        <thead>
          <tr>
            <th className="col-check">
              <input
                type="checkbox"
                aria-label="Select all tasks"
                checked={allChecked}
                onChange={(e) => onToggleAll(e.target.checked)}
              />
            </th>
            <th>Title</th>
            <th>Priority</th>
            <th>Status</th>
            <th>Assignee</th>
          </tr>
        </thead>
        <tbody>
          {tasks.map((t) => (
            <tr key={t.id} className={selected.has(t.id) ? 'selected' : undefined}>
              <td className="col-check">
                <input
                  type="checkbox"
                  aria-label={`Select ${t.title}`}
                  checked={selected.has(t.id)}
                  onChange={() => onToggle(t.id)}
                />
              </td>
              <td>
                <div className="cell-title">{t.title}</div>
                {t.description && <div className="cell-desc">{t.description}</div>}
              </td>
              <td><PriorityBadge priority={t.priority} /></td>
              <td>
                {onStatusChange ? (
                  <>
                    <StatusSelect
                      status={t.status}
                      label={`Status of ${t.title}`}
                      // The API rejects status changes on unassigned tasks (409).
                      disabled={!t.assigned_to || updatingIds?.has(t.id)}
                      hint={t.assigned_to ? undefined : 'Assign the task before changing its status'}
                      onChange={(status) => onStatusChange(t, status)}
                    />
                    {!t.assigned_to && <div className="cell-desc">Assign to change status</div>}
                  </>
                ) : (
                  <StatusBadge status={t.status} />
                )}
              </td>
              <td className={t.assigned_to ? undefined : 'muted'}>{t.assigned_to ?? 'Unassigned'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
