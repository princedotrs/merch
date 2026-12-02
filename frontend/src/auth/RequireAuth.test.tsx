import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { renderAt, seedAuth, STAFF } from '../test/renderWithProviders';
import { RequireAuth } from './RequireAuth';

describe('RequireAuth', () => {
  it('redirects unauthenticated users to /login', async () => {
    renderAt('/secret', <RequireAuth><div>SECRET</div></RequireAuth>);
    expect(await screen.findByText('LOGIN ROUTE')).toBeInTheDocument();
  });

  it('redirects non-admins away from admin-only routes', async () => {
    seedAuth(STAFF);
    renderAt('/secret', <RequireAuth role="admin"><div>SECRET</div></RequireAuth>);
    expect(await screen.findByText('MY TASKS ROUTE')).toBeInTheDocument();
  });

  it('renders children for authorised users', () => {
    seedAuth(STAFF);
    renderAt('/secret', <RequireAuth><div>SECRET</div></RequireAuth>);
    expect(screen.getByText('SECRET')).toBeInTheDocument();
  });
});
