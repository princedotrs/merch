import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { TaskDto } from '../api/types';
import { ApiError } from '../api/client';
import { ADMIN, renderAt, seedAuth, STAFF } from '../test/renderWithProviders';
import { AdminPage } from './AdminPage';

vi.mock('../api/tasks', () => ({
  listTasks: vi.fn(),
  createTask: vi.fn(),
  assignTasks: vi.fn(),
  updateTask: vi.fn(),
}));
vi.mock('../api/users', () => ({ listUsers: vi.fn() }));
import * as tasksApi from '../api/tasks';
import * as usersApi from '../api/users';

const task = (id: string, title: string, assigned_to: string | null = null): TaskDto => ({
  id,
  title,
  description: '',
  status: 'todo',
  priority: 'medium',
  created_by: ADMIN.email,
  assigned_to,
  created_at: '2026-12-01T10:00:00Z',
  updated_at: '2026-12-01T10:00:00Z',
});

describe('AdminPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    seedAuth(ADMIN);
    vi.mocked(usersApi.listUsers).mockResolvedValue({ users: [STAFF] });
  });

  it('creates a task and assigns selected tasks to James Bond by default', async () => {
    vi.mocked(tasksApi.listTasks).mockResolvedValue({ tasks: [task('a', 'Alpha'), task('b', 'Beta')] });
    vi.mocked(tasksApi.createTask).mockResolvedValue(task('c', 'Gamma'));
    vi.mocked(tasksApi.assignTasks).mockImplementation(async ({ task_ids, assignee_email }) => ({
      assigned_to: assignee_email,
      tasks: task_ids.map((id) => task(id, id === 'a' ? 'Alpha' : id === 'b' ? 'Beta' : 'Gamma', assignee_email)),
    }));

    renderAt('/admin', <AdminPage />);
    expect(await screen.findByText('Alpha')).toBeInTheDocument();
    expect(await screen.findByRole('combobox', { name: 'Assignee' })).toHaveValue(STAFF.email);

    await userEvent.type(screen.getByLabelText('Title'), 'Gamma');
    await userEvent.click(screen.getByRole('button', { name: 'Create task' }));
    expect(await screen.findByText('Task created: "Gamma"')).toBeInTheDocument();

    await userEvent.click(screen.getByRole('checkbox', { name: 'Select all tasks' }));
    await userEvent.click(screen.getByRole('button', { name: 'Assign selected (3)' }));
    expect(tasksApi.assignTasks).toHaveBeenCalledWith({
      task_ids: expect.arrayContaining(['a', 'b', 'c']),
      assignee_email: STAFF.email,
    });
    expect(await screen.findByText(`3 tasks assigned to ${STAFF.email}`)).toBeInTheDocument();
    expect(screen.getAllByText(STAFF.email).length).toBeGreaterThanOrEqual(3);
  });

  it('shows the empty state when there are no tasks', async () => {
    vi.mocked(tasksApi.listTasks).mockResolvedValue({ tasks: [] });
    renderAt('/admin', <AdminPage />);
    expect(await screen.findByText('No tasks yet')).toBeInTheDocument();
  });
  it('disables status changes for unassigned tasks', async () => {
    vi.mocked(tasksApi.listTasks).mockResolvedValue({
      tasks: [task('a', 'Alpha'), task('b', 'Beta', STAFF.email)],
    });
    renderAt('/admin', <AdminPage />);
    expect(await screen.findByRole('combobox', { name: 'Status of Alpha' })).toBeDisabled();
    expect(screen.getByRole('combobox', { name: 'Status of Beta' })).toBeEnabled();
    expect(screen.getByText('Assign to change status')).toBeInTheDocument();
  });

  it('moves a task through the status workflow and disables skipping to Done', async () => {
    vi.mocked(tasksApi.listTasks).mockResolvedValue({ tasks: [task('a', 'Alpha', STAFF.email)] });
    vi.mocked(tasksApi.updateTask).mockImplementation(async (id, body) => ({
      ...task(id, 'Alpha', STAFF.email),
      status: body.status ?? 'todo',
    }));

    renderAt('/admin', <AdminPage />);
    const select = await screen.findByRole('combobox', { name: 'Status of Alpha' });
    expect(select).toHaveValue('todo');
    expect(within(select).getByRole('option', { name: 'Done (start it first)' })).toBeDisabled();

    await userEvent.selectOptions(select, 'in_progress');
    expect(tasksApi.updateTask).toHaveBeenCalledWith('a', { status: 'in_progress' });
    expect(await screen.findByText('"Alpha" moved to In progress')).toBeInTheDocument();

    const updated = screen.getByRole('combobox', { name: 'Status of Alpha' });
    expect(within(updated).getByRole('option', { name: 'Done' })).toBeEnabled();
    await userEvent.selectOptions(updated, 'done');
    expect(tasksApi.updateTask).toHaveBeenLastCalledWith('a', { status: 'done' });
    expect(await screen.findByText('"Alpha" moved to Done')).toBeInTheDocument();
  });

  it('shows the API error when a status change is rejected', async () => {
    vi.mocked(tasksApi.listTasks).mockResolvedValue({ tasks: [task('a', 'Alpha', STAFF.email)] });
    vi.mocked(tasksApi.updateTask).mockRejectedValue(
      new ApiError(409, 'conflict', 'a task must be in_progress before it can be done'),
    );

    renderAt('/admin', <AdminPage />);
    await userEvent.selectOptions(
      await screen.findByRole('combobox', { name: 'Status of Alpha' }),
      'in_progress',
    );
    expect(await screen.findByText(/must be in_progress before it can be done/)).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Status of Alpha' })).toHaveValue('todo');
  });
});
