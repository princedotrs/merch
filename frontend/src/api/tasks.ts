import { request } from './client';
import type {
  AssignTasksRequest,
  AssignTasksResponse,
  CreateTaskRequest,
  ListTasksResponse,
  TaskDto,
  UpdateTaskRequest,
  ViewMyTasksResponse,
} from './types';

export function createTask(body: CreateTaskRequest): Promise<TaskDto> {
  return request<TaskDto>('/tasks', { method: 'POST', body });
}

export function listTasks(): Promise<ListTasksResponse> {
  return request<ListTasksResponse>('/tasks');
}

export function updateTask(id: string, body: UpdateTaskRequest): Promise<TaskDto> {
  return request<TaskDto>(`/tasks/${encodeURIComponent(id)}`, { method: 'PATCH', body });
}

export function assignTasks(body: AssignTasksRequest): Promise<AssignTasksResponse> {
  return request<AssignTasksResponse>('/tasks/assign', { method: 'POST', body });
}

export function viewMyTasks(): Promise<ViewMyTasksResponse> {
  return request<ViewMyTasksResponse>('/tasks/view-my-tasks');
}
