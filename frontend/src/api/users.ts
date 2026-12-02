import { request } from './client';
import type { ListUsersResponse, Role } from './types';

export function listUsers(role?: Role): Promise<ListUsersResponse> {
  return request<ListUsersResponse>('/users', { query: { role } });
}
