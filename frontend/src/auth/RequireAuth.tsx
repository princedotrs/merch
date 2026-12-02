import { Navigate, useLocation } from 'react-router-dom';
import type { ReactNode } from 'react';
import type { Role } from '../api/types';
import { useAuth } from './AuthContext';

interface Props {
  children: ReactNode;
  /** If set, users without this role are redirected to /my-tasks. */
  role?: Role;
}

export function RequireAuth({ children, role }: Props) {
  const { isAuthenticated, user } = useAuth();
  const location = useLocation();

  if (!isAuthenticated) {
    return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  }
  if (role && user?.role !== role) {
    return <Navigate to="/my-tasks" replace />;
  }
  return <>{children}</>;
}
