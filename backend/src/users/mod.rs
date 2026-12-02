//! User directory (admin only).

pub mod repo;

use axum::{
    extract::{rejection::QueryRejection, Query, State},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::AdminUser,
    error::{AppError, AppResult},
    models::{Role, UserDto},
    state::AppState,
};

/// Routes: GET /users?role=<admin|staff>.
pub fn router() -> Router<AppState> {
    Router::new().route("/users", get(list_users))
}

#[derive(Debug, Deserialize)]
pub struct ListUsersQuery {
    pub role: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UsersResponse {
    pub users: Vec<UserDto>,
}

/// Parses a role filter; an empty value means "no filter".
fn parse_role(raw: Option<&str>) -> AppResult<Option<Role>> {
    match raw.map(|r| r.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => Ok(None),
        Some("admin") => Ok(Some(Role::Admin)),
        Some("staff") => Ok(Some(Role::Staff)),
        Some(other) => Err(AppError::BadRequest(format!(
            "Invalid role '{other}': expected 'admin' or 'staff'"
        ))),
    }
}

async fn list_users(
    State(state): State<AppState>,
    _admin: AdminUser,
    query: Result<Query<ListUsersQuery>, QueryRejection>,
) -> AppResult<Json<UsersResponse>> {
    let Query(query) = query.map_err(|e| AppError::BadRequest(e.body_text()))?;
    let role = parse_role(query.role.as_deref())?;
    let users = repo::list(&state.pool, role).await?;
    Ok(Json(UsersResponse {
        users: users.iter().map(UserDto::from).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_filter_parsing() {
        assert_eq!(parse_role(None).unwrap(), None);
        assert_eq!(parse_role(Some("")).unwrap(), None);
        assert_eq!(parse_role(Some("Staff")).unwrap(), Some(Role::Staff));
        assert_eq!(parse_role(Some("admin")).unwrap(), Some(Role::Admin));
        assert!(parse_role(Some("root")).is_err());
    }
}
