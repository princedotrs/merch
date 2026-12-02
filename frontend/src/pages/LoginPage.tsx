import { useState } from 'react';
import type { FormEvent } from 'react';
import { Navigate, useNavigate } from 'react-router-dom';
import * as authApi from '../api/auth';
import { errorMessage } from '../api/client';
import type { LoginResponse, SeedUsersResponse } from '../api/types';
import { homePathFor, useAuth } from '../auth/AuthContext';
import { Alert } from '../components/Alert';

const QUICK_FILL = [
  { label: 'Admin', email: 'admin@example.com', password: 'Admin@12345' },
  { label: 'James Bond (staff)', email: 'jamesbond@example.com', password: 'Bond@007007' },
];

type Notice = { kind: 'success' | 'error' | 'info'; text: string } | null;

export function LoginPage() {
  const { isAuthenticated, user, login, sessionExpired } = useAuth();
  const navigate = useNavigate();

  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [challenge, setChallenge] = useState<LoginResponse | null>(null);
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>(
    sessionExpired ? { kind: 'info', text: 'Your session has expired. Please sign in again.' } : null,
  );

  // Dev helpers
  const [seed, setSeed] = useState<SeedUsersResponse | null>(null);
  const [seeding, setSeeding] = useState(false);
  const [fetchingCode, setFetchingCode] = useState(false);

  if (isAuthenticated) return <Navigate to={homePathFor(user)} replace />;

  async function handleLogin(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      const res = await authApi.login({ email: email.trim(), password });
      setChallenge(res);
      setCode('');
    } catch (err) {
      setNotice({ kind: 'error', text: errorMessage(err) });
    } finally {
      setBusy(false);
    }
  }

  async function handleVerify(e: FormEvent) {
    e.preventDefault();
    if (!challenge) return;
    setBusy(true);
    setNotice(null);
    try {
      const res = await authApi.verify2fa({ login_challenge_id: challenge.login_challenge_id, code: code.trim() });
      login(res.access_token, res.user, res.expires_in);
      navigate(homePathFor(res.user), { replace: true });
    } catch (err) {
      setNotice({ kind: 'error', text: errorMessage(err) });
      setBusy(false);
    }
  }

  async function handleFetchCode() {
    setFetchingCode(true);
    setNotice(null);
    try {
      const log = await authApi.latestEmailLog(email.trim() || undefined);
      setCode(log.code);
      setNotice({ kind: 'info', text: `Dev: filled code from email log sent to ${log.to}.` });
    } catch (err) {
      setNotice({ kind: 'error', text: `Dev: could not fetch code — ${errorMessage(err)}` });
    } finally {
      setFetchingCode(false);
    }
  }

  async function handleSeed() {
    setSeeding(true);
    setNotice(null);
    try {
      const res = await authApi.seedUsers();
      setSeed(res);
      setNotice({ kind: 'success', text: `Seeded ${res.users.length} users.` });
    } catch (err) {
      setNotice({ kind: 'error', text: `Dev: seeding failed — ${errorMessage(err)}` });
    } finally {
      setSeeding(false);
    }
  }

  function backToCredentials() {
    setChallenge(null);
    setCode('');
    setNotice(null);
  }

  return (
    <div className="login-page">
      <div className="card login-card">
        <h1>Sign in</h1>
        <p className="muted">Task Manager · two-step verification</p>

        {notice && (
          <Alert kind={notice.kind} onClose={() => setNotice(null)}>
            {notice.text}
          </Alert>
        )}

        {!challenge ? (
          <form className="form" onSubmit={handleLogin} aria-label="Login form">
            <label className="field">
              <span>Email</span>
              <input
                type="email"
                autoComplete="username"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
              />
            </label>
            <label className="field">
              <span>Password</span>
              <input
                type="password"
                autoComplete="current-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                required
              />
            </label>
            <button className="btn btn-primary btn-block" type="submit" disabled={busy}>
              {busy ? 'Signing in…' : 'Continue'}
            </button>
            <div className="quick-fill">
              <span className="muted small">Quick fill:</span>
              {QUICK_FILL.map((q) => (
                <button
                  key={q.email}
                  type="button"
                  className="btn btn-small"
                  onClick={() => {
                    setEmail(q.email);
                    setPassword(q.password);
                  }}
                >
                  {q.label}
                </button>
              ))}
            </div>
          </form>
        ) : (
          <form className="form" onSubmit={handleVerify} aria-label="Verification form">
            <Alert kind="info">{challenge.message}</Alert>
            <label className="field">
              <span>6-digit verification code</span>
              <input
                className="code-input"
                inputMode="numeric"
                autoComplete="one-time-code"
                pattern="\d{6}"
                maxLength={6}
                placeholder="123456"
                value={code}
                onChange={(e) => setCode(e.target.value.replace(/\D/g, '').slice(0, 6))}
                required
                autoFocus
              />
            </label>
            <button className="btn btn-primary btn-block" type="submit" disabled={busy || code.length !== 6}>
              {busy ? 'Verifying…' : 'Verify & sign in'}
            </button>
            <div className="dev-box">
              <span className="dev-tag">Development only</span>
              <button type="button" className="btn btn-dev" onClick={handleFetchCode} disabled={fetchingCode}>
                {fetchingCode ? 'Fetching…' : 'Dev: fetch code from email log'}
              </button>
            </div>
            <button type="button" className="btn btn-link" onClick={backToCredentials}>
              ← Use a different account
            </button>
          </form>
        )}
      </div>

      <div className="card dev-card">
        <div className="dev-card-head">
          <span className="dev-tag">Development only</span>
          <button type="button" className="btn btn-dev" onClick={handleSeed} disabled={seeding}>
            {seeding ? 'Seeding…' : 'Dev: seed users'}
          </button>
        </div>
        <p className="muted small">
          Calls <code>POST /seed/users</code> to create or reset the Admin and James Bond accounts.
        </p>
        {seed && (
          <table className="cred-table" aria-label="Seeded credentials">
            <thead>
              <tr>
                <th>Email</th>
                <th>Password</th>
                <th>Role</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {seed.credentials.map((c) => {
                const u = seed.users.find((x) => x.email === c.email);
                return (
                  <tr key={c.email}>
                    <td>{c.email}</td>
                    <td><code>{c.password}</code></td>
                    <td>{u?.role ?? '—'}</td>
                    <td>
                      <button
                        type="button"
                        className="btn btn-small"
                        onClick={() => {
                          setChallenge(null);
                          setEmail(c.email);
                          setPassword(c.password);
                        }}
                      >
                        Use
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
