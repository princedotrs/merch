import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../api/client';
import { ADMIN, renderAt, STAFF } from '../test/renderWithProviders';
import { LoginPage } from './LoginPage';

vi.mock('../api/auth', () => ({
  login: vi.fn(),
  verify2fa: vi.fn(),
  me: vi.fn(),
  seedUsers: vi.fn(),
  latestEmailLog: vi.fn(),
}));
import * as authApi from '../api/auth';

const login = vi.mocked(authApi.login);
const verify2fa = vi.mocked(authApi.verify2fa);
const latestEmailLog = vi.mocked(authApi.latestEmailLog);
const seedUsers = vi.mocked(authApi.seedUsers);

describe('LoginPage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  async function submitCredentials(email: string, password: string) {
    await userEvent.type(screen.getByLabelText('Email'), email);
    await userEvent.type(screen.getByLabelText('Password'), password);
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
  }

  it('moves to the code step after login, fills the code via dev helper and signs in', async () => {
    login.mockResolvedValue({
      login_challenge_id: 'ch-1',
      expires_at: '2026-12-02T10:05:00Z',
      message: 'Verification code sent to j***@example.com',
    });
    latestEmailLog.mockResolvedValue({
      id: 'e1',
      to: STAFF.email,
      subject: 'Your login verification code',
      body: 'Your verification code is: 654321.',
      code: '654321',
      created_at: '2026-12-02T10:00:00Z',
    });
    verify2fa.mockResolvedValue({ access_token: 'jwt', token_type: 'Bearer', expires_in: 3600, user: STAFF });

    renderAt('/login', <LoginPage />);
    await submitCredentials(STAFF.email, 'Bond@007007');

    expect(login).toHaveBeenCalledWith({ email: STAFF.email, password: 'Bond@007007' });
    expect(await screen.findByText('Verification code sent to j***@example.com')).toBeInTheDocument();
    expect(screen.getByLabelText('6-digit verification code')).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Dev: fetch code from email log' }));
    expect(latestEmailLog).toHaveBeenCalledWith(STAFF.email);
    expect(await screen.findByDisplayValue('654321')).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Verify & sign in' }));
    expect(verify2fa).toHaveBeenCalledWith({ login_challenge_id: 'ch-1', code: '654321' });
    expect(await screen.findByText('MY TASKS ROUTE')).toBeInTheDocument();
    expect(JSON.parse(localStorage.getItem('taskapp.auth')!)).toMatchObject({ token: 'jwt', user: STAFF });
  });

  it('sends admins to /admin after verification', async () => {
    login.mockResolvedValue({ login_challenge_id: 'ch-2', expires_at: '', message: 'Verification code sent to a***@example.com' });
    verify2fa.mockResolvedValue({ access_token: 'jwt', token_type: 'Bearer', expires_in: 3600, user: ADMIN });

    renderAt('/login', <LoginPage />);
    await submitCredentials(ADMIN.email, 'Admin@12345');
    await userEvent.type(await screen.findByLabelText('6-digit verification code'), '111222');
    await userEvent.click(screen.getByRole('button', { name: 'Verify & sign in' }));
    expect(await screen.findByText('ADMIN ROUTE')).toBeInTheDocument();
  });

  it('shows an error for bad credentials and stays on step one', async () => {
    login.mockRejectedValue(new ApiError(401, 'unauthorized', 'Invalid email or password'));
    renderAt('/login', <LoginPage />);
    await submitCredentials('x@example.com', 'nope');
    expect(await screen.findByRole('alert')).toHaveTextContent('Invalid email or password');
    expect(screen.queryByLabelText('6-digit verification code')).not.toBeInTheDocument();
  });

  it('seeds users and shows credentials', async () => {
    seedUsers.mockResolvedValue({
      users: [ADMIN, STAFF],
      credentials: [
        { email: ADMIN.email, password: 'Admin@12345' },
        { email: STAFF.email, password: 'Bond@007007' },
      ],
    });
    renderAt('/login', <LoginPage />);
    await userEvent.click(screen.getByRole('button', { name: 'Dev: seed users' }));
    expect(await screen.findByText('Bond@007007')).toBeInTheDocument();
    expect(screen.getByText('Admin@12345')).toBeInTheDocument();
  });
});
