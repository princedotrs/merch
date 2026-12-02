import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../api/client';
import type { ViewMyTasksResponse } from '../api/types';
import { renderAt, seedAuth, STAFF } from '../test/renderWithProviders';
import { MyTasksPage } from './MyTasksPage';

vi.mock('../api/tasks', () => ({
  viewMyTasks: vi.fn(),
  createTask: vi.fn(),
}));
import * as tasksApi from '../api/tasks';

const viewMyTasks = vi.mocked(tasksApi.viewMyTasks);
const createTask = vi.mocked(tasksApi.createTask);

function response(hit: boolean, n = 3): ViewMyTasksResponse {
  const priorities = ['high', 'medium', 'low'] as const;
  return {
    user: { email: STAFF.email, role: 'staff' },
    tasks: Array.from({ length: n }, (_, i) => ({
      id: `t${i}`,
      title: `Task ${i + 1}`,
      description: `Description ${i + 1}`,
      status: 'todo',
      priority: priorities[i % 3],
      assigned_to: STAFF.email,
      created_at: '2026-12-01T10:00:00Z',
      updated_at: '2026-12-01T10:00:00Z',
    })),
    summary: { total_assigned_tasks: n },
    cache: { hit },
  };
}

describe('MyTasksPage', () => {
  beforeEach(() => {
    viewMyTasks.mockReset();
    createTask.mockReset();
    seedAuth(STAFF);
  });

  it('renders tasks, summary and the cache badge; refresh flips to cache hit', async () => {
    viewMyTasks.mockResolvedValueOnce(response(false)).mockResolvedValueOnce(response(true));
    renderAt('/my-tasks', <MyTasksPage />);

    expect(screen.getByText(/loading your tasks/i)).toBeInTheDocument();
    expect(await screen.findByText('Task 1')).toBeInTheDocument();
    expect(screen.getAllByTestId('task-card')).toHaveLength(3);
    expect(screen.getByTestId('summary-total')).toHaveTextContent('3');
    expect(screen.getByText('High priority')).toBeInTheDocument();
    expect(screen.getAllByText(`Assigned to: ${STAFF.email}`)).toHaveLength(3);
    expect(screen.getByTestId('cache-badge')).toHaveTextContent('Loaded from database');

    await userEvent.click(screen.getByRole('button', { name: 'Refresh' }));
    await waitFor(() => expect(screen.getByTestId('cache-badge')).toHaveTextContent('Served from cache'));
    expect(viewMyTasks).toHaveBeenCalledTimes(2);
  });

  it('shows the empty state', async () => {
    viewMyTasks.mockResolvedValue(response(false, 0));
    renderAt('/my-tasks', <MyTasksPage />);
    expect(await screen.findByText('No tasks assigned to you yet')).toBeInTheDocument();
    expect(screen.getByTestId('summary-total')).toHaveTextContent('0');
  });

  it('shows an error state', async () => {
    viewMyTasks.mockRejectedValue(new ApiError(500, 'internal_error', 'Database down'));
    renderAt('/my-tasks', <MyTasksPage />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Database down');
  });

  it('shows the 403 message when staff tries to create a task', async () => {
    viewMyTasks.mockResolvedValue(response(false));
    createTask.mockRejectedValue(new ApiError(403, 'forbidden', 'Only admins can create tasks'));
    renderAt('/my-tasks', <MyTasksPage />);
    await screen.findByText('Task 1');

    await userEvent.type(screen.getByLabelText('Title'), 'Sneaky task');
    await userEvent.click(screen.getByRole('button', { name: 'Try to create task' }));

    expect(
      await screen.findByText('Access denied: only admins can create tasks (403 Forbidden)'),
    ).toBeInTheDocument();
    expect(createTask).toHaveBeenCalledWith(expect.objectContaining({ title: 'Sneaky task' }));
  });
});
