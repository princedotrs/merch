import { render } from '@testing-library/react';
import type { ReactElement } from 'react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import type { UserDto } from '../api/types';
import { AuthProvider } from '../auth/AuthContext';

export const STAFF: UserDto = { id: 'u2', full_name: 'James Bond', email: 'jamesbond@example.com', role: 'staff' };
export const ADMIN: UserDto = { id: 'u1', full_name: 'Admin', email: 'admin@example.com', role: 'admin' };

export function seedAuth(user: UserDto, token = 'test-token') {
  localStorage.setItem('taskapp.auth', JSON.stringify({ token, user, expiresAt: Date.now() + 3_600_000 }));
}

/** Renders `element` at `path`, with stub pages for the other routes so redirects are observable. */
export function renderAt(path: string, element: ReactElement) {
  return render(
    <MemoryRouter initialEntries={[path]} future={{ v7_startTransition: true, v7_relativeSplatPath: true }}>
      <AuthProvider>
        <Routes>
          <Route path={path} element={element} />
          <Route path="/login" element={<div>LOGIN ROUTE</div>} />
          <Route path="/admin" element={<div>ADMIN ROUTE</div>} />
          <Route path="/my-tasks" element={<div>MY TASKS ROUTE</div>} />
        </Routes>
      </AuthProvider>
    </MemoryRouter>,
  );
}
