import { canChangeStatus, TASK_STATUSES, type TaskStatus } from '../api/types';
import { statusLabel } from './Badges';

interface Props {
  status: TaskStatus;
  label: string;
  disabled?: boolean;
  /** Shown as a tooltip when the select is disabled for a business reason. */
  hint?: string;
  onChange: (status: TaskStatus) => void;
}

/** Status dropdown that only offers transitions the API allows. */
export function StatusSelect({ status, label, disabled, hint, onChange }: Props) {
  return (
    <select
      className={`status-select status-${status}`}
      aria-label={label}
      value={status}
      disabled={disabled}
      title={hint}
      onChange={(e) => onChange(e.target.value as TaskStatus)}
    >
      {TASK_STATUSES.map((s) => {
        const allowed = canChangeStatus(status, s);
        return (
          <option key={s} value={s} disabled={!allowed}>
            {statusLabel(s)}
            {allowed ? '' : ' (start it first)'}
          </option>
        );
      })}
    </select>
  );
}
