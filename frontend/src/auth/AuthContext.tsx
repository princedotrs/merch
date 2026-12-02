import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { setTokenGetter, setUnauthorizedHandler } from '../api/client';
import type { UserDto } from '../api/types';

const STORAGE_KEY = 'taskapp.auth';

interface StoredAuth {
  token: string;
  user: UserDto;
  /** epoch ms */
  expiresAt: number;
}

export interface AuthContextValue {
  token: string | null;
  user: UserDto | null;
  isAuthenticated: boolean;
  isAdmin: boolean;
  /** Set when the session ended because the API returned 401. */
  sessionExpired: boolean;
  login: (token: string, user: UserDto, expiresInSeconds: number) => void;
  logout: () => void;
}

const AuthContext = createContext<AuthContextValue | null>(null);

function loadStored(): StoredAuth | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as StoredAuth;
    if (!parsed.token || !parsed.user || Date.now() >= parsed.expiresAt) {
      localStorage.removeItem(STORAGE_KEY);
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const [auth, setAuth] = useState<StoredAuth | null>(() => loadStored());
  const [sessionExpired, setSessionExpired] = useState(false);

  const login = useCallback((token: string, user: UserDto, expiresInSeconds: number) => {
    const next: StoredAuth = { token, user, expiresAt: Date.now() + expiresInSeconds * 1000 };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      /* storage unavailable: keep in memory only */
    }
    setSessionExpired(false);
    setAuth(next);
  }, []);

  const clear = useCallback(() => {
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch {
      /* ignore */
    }
    setAuth(null);
  }, []);

  const logout = useCallback(() => {
    setSessionExpired(false);
    clear();
  }, [clear]);

  // Keep the API client in sync with the current token, and log out on 401.
  const token = auth?.token ?? null;
  setTokenGetter(() => token);
  useEffect(() => {
    setUnauthorizedHandler(() => {
      setSessionExpired(true);
      clear();
    });
    return () => setUnauthorizedHandler(null);
  }, [clear]);

  const value = useMemo<AuthContextValue>(
    () => ({
      token,
      user: auth?.user ?? null,
      isAuthenticated: !!auth,
      isAdmin: auth?.user.role === 'admin',
      sessionExpired,
      login,
      logout,
    }),
    [auth, token, sessionExpired, login, logout],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('useAuth must be used inside <AuthProvider>');
  return ctx;
}

export function homePathFor(user: UserDto | null): string {
  return user?.role === 'admin' ? '/admin' : '/my-tasks';
}
