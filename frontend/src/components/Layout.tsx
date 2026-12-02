import { NavLink, Outlet, useNavigate } from 'react-router-dom';
import { useAuth } from '../auth/AuthContext';

export function Layout() {
  const { user, isAdmin, logout } = useAuth();
  const navigate = useNavigate();

  function handleLogout() {
    logout();
    navigate('/login', { replace: true });
  }

  return (
    <div className="app">
      <header className="header">
        <div className="header-inner">
          <span className="brand">Task Manager</span>
          <nav className="nav">
            {isAdmin && <NavLink to="/admin">Admin</NavLink>}
            <NavLink to="/my-tasks">My Tasks</NavLink>
          </nav>
          <div className="header-user">
            {user && (
              <span className="user-chip" data-testid="current-user">
                {user.email} <span className={`role role-${user.role}`}>{user.role}</span>
              </span>
            )}
            <button type="button" className="btn btn-ghost" onClick={handleLogout}>
              Log out
            </button>
          </div>
        </div>
      </header>
      <main className="main">
        <Outlet />
      </main>
    </div>
  );
}
