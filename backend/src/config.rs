use std::env;

/// Runtime configuration loaded from environment variables (see `.env.example`).
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// `None` → use the in-memory cache.
    pub redis_url: Option<String>,
    pub jwt_secret: String,
    pub jwt_ttl_minutes: i64,
    pub two_factor_ttl_seconds: i64,
    pub two_factor_max_attempts: i32,
    pub cache_ttl_seconds: u64,
    pub app_env: String,
    /// Enables `/seed/*` and `/dev/*` routes.
    pub dev_endpoints_enabled: bool,
    pub bind_addr: String,
    pub cors_origin: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let app_env = var_or("APP_ENV", "development");
        let jwt_secret =
            env::var("JWT_SECRET").map_err(|_| "JWT_SECRET must be set".to_string())?;
        if jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 characters".into());
        }

        Ok(Self {
            database_url: env::var("DATABASE_URL")
                .map_err(|_| "DATABASE_URL must be set".to_string())?,
            redis_url: env::var("REDIS_URL").ok().filter(|v| !v.trim().is_empty()),
            jwt_secret,
            jwt_ttl_minutes: parse_or("JWT_TTL_MINUTES", 60)?,
            two_factor_ttl_seconds: parse_or("TWO_FACTOR_TTL_SECONDS", 300)?,
            two_factor_max_attempts: parse_or("TWO_FACTOR_MAX_ATTEMPTS", 5)?,
            cache_ttl_seconds: parse_or("CACHE_TTL_SECONDS", 60)?,
            // Dev routes are never mounted outside development, whatever the flag says.
            dev_endpoints_enabled: app_env == "development"
                && parse_or("ENABLE_DEV_ENDPOINTS", true)?,
            app_env,
            bind_addr: var_or("BIND_ADDR", "0.0.0.0:8080"),
            cors_origin: var_or("CORS_ORIGIN", "http://localhost:5173"),
        })
    }

    /// Deterministic config for integration tests.
    pub fn for_tests() -> Self {
        Self {
            database_url: String::new(),
            redis_url: None,
            jwt_secret: "test-secret-test-secret-test-secret-0123456789".into(),
            jwt_ttl_minutes: 60,
            two_factor_ttl_seconds: 300,
            two_factor_max_attempts: 5,
            cache_ttl_seconds: 60,
            app_env: "test".into(),
            dev_endpoints_enabled: true,
            bind_addr: "127.0.0.1:0".into(),
            cors_origin: "http://localhost:5173".into(),
        }
    }
}

fn var_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn parse_or<T: std::str::FromStr>(key: &str, default: T) -> Result<T, String> {
    match env::var(key) {
        Ok(v) if !v.trim().is_empty() => v
            .trim()
            .parse()
            .map_err(|_| format!("{key} has an invalid value: {v}")),
        _ => Ok(default),
    }
}
