// DTO types mirroring docs/api-contract.md

export type Role = 'admin' | 'staff';
export type TaskStatus = 'todo' | 'in_progress' | 'done';
export type TaskPriority = 'low' | 'medium' | 'high';

export const TASK_STATUSES: TaskStatus[] = ['todo', 'in_progress', 'done'];
export const TASK_PRIORITIES: TaskPriority[] = ['low', 'medium', 'high'];

/**
 * Mirrors the API's status workflow (todo → in_progress → done): a task can
 * only become `done` from `in_progress`. The server enforces this too (409).
 */
export function canChangeStatus(from: TaskStatus, to: TaskStatus): boolean {
  return to !== 'done' || from === 'in_progress' || from === 'done';
}

export interface UserDto {
  id: string;
  full_name: string;
  email: string;
  role: Role;
}

export interface TaskDto {
  id: string;
  title: string;
  description: string;
  status: TaskStatus;
  priority: TaskPriority;
  created_by: string;
  assigned_to: string | null;
  created_at: string;
  updated_at: string;
}

/** Tasks returned by /tasks/view-my-tasks (created_by is not guaranteed there). */
export type MyTaskDto = Omit<TaskDto, 'created_by'> & { created_by?: string };

export interface ApiErrorBody {
  error: { code: string; message: string };
}

export interface SeedUsersResponse {
  users: UserDto[];
  credentials: { email: string; password: string }[];
}

export interface LoginRequest {
  email: string;
  password: string;
}

export interface LoginResponse {
  login_challenge_id: string;
  expires_at: string;
  message: string;
}

export interface EmailLogDto {
  id: string;
  to: string;
  subject: string;
  body: string;
  code: string;
  created_at: string;
}

export interface Verify2faRequest {
  login_challenge_id: string;
  code: string;
}

export interface Verify2faResponse {
  access_token: string;
  token_type: string;
  expires_in: number;
  user: UserDto;
}

export interface ListUsersResponse {
  users: UserDto[];
}

export interface CreateTaskRequest {
  title: string;
  description?: string;
  priority?: TaskPriority;
  status?: TaskStatus;
}

export type UpdateTaskRequest = Partial<CreateTaskRequest>;

export interface ListTasksResponse {
  tasks: TaskDto[];
}

export interface AssignTasksRequest {
  task_ids: string[];
  assignee_email: string;
}

export interface AssignTasksResponse {
  assigned_to: string;
  tasks: TaskDto[];
}

export interface ViewMyTasksResponse {
  user: { email: string; role: Role };
  tasks: MyTaskDto[];
  summary: { total_assigned_tasks: number };
  cache: { hit: boolean };
}
