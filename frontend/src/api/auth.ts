import { request } from './client';
import type {
  EmailLogDto,
  LoginRequest,
  LoginResponse,
  SeedUsersResponse,
  UserDto,
  Verify2faRequest,
  Verify2faResponse,
} from './types';

export function login(body: LoginRequest): Promise<LoginResponse> {
  return request<LoginResponse>('/auth/login', { method: 'POST', body, auth: false });
}

export function verify2fa(body: Verify2faRequest): Promise<Verify2faResponse> {
  return request<Verify2faResponse>('/auth/verify-2fa', { method: 'POST', body, auth: false });
}

export function me(): Promise<UserDto> {
  return request<UserDto>('/auth/me');
}

/** Dev only: create/reset the Admin and James Bond accounts. */
export function seedUsers(): Promise<SeedUsersResponse> {
  return request<SeedUsersResponse>('/seed/users', { method: 'POST', auth: false });
}

/** Dev only: latest "sent" email (contains the 2FA code). */
export function latestEmailLog(email?: string): Promise<EmailLogDto> {
  return request<EmailLogDto>('/dev/email-logs/latest', { auth: false, query: { email } });
}
