use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode}};
use password_hash::rand_core::OsRng;
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use super_debate_protocol::{AuthResponse, LoginRequest, SignUpRequest};
use crate::{error::ApiError, state::AppState};

const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(FromRow)]
struct UserCredential {
    username: String,
    password_hash: String,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn password_hash(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| {
            tracing::error!(error = %error, "Password hashing failed");
            ApiError::internal()
        })
}

fn verify_password(password: &str, encoded: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded) else { return false; };
    Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok()
}

fn validate_credentials(username: &str, password: &str) -> Result<(String, String), ApiError> {
    let username = username.trim().to_ascii_lowercase();
    if !(3..=20).contains(&username.len())
        || !username.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(ApiError::bad_request("Brugernavnet skal være 3–20 tegn og må kun indeholde a-z, 0-9, punktum, bindestreg og underscore."));
    }
    if !(8..=256).contains(&password.len()) {
        return Err(ApiError::bad_request("Adgangskoden skal være mindst 8 tegn."));
    }
    Ok((username, password.to_owned()))
}

async fn issue_session(state: &AppState, username: &str) -> Result<Json<AuthResponse>, ApiError> {
    let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let digest = token_hash(&token);
    let timestamp = now();
    sqlx::query("INSERT INTO sessions (token_hash, username, created_at, expires_at) VALUES ($1, $2, $3, $4)")
        .bind(digest)
        .bind(username)
        .bind(timestamp)
        .bind(timestamp + SESSION_SECONDS)
        .execute(&state.db)
        .await?;
    Ok(Json(AuthResponse { token, username: username.to_owned() }))
}

pub async fn signup(
    State(state): State<AppState>,
    Json(payload): Json<SignUpRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    if state.invite_code.is_empty() || payload.invite_code.trim() != state.invite_code {
        return Err(ApiError::forbidden("Invitationskoden er forkert."));
    }
    let (username, password) = validate_credentials(&payload.username, &payload.password)?;
    let encoded = password_hash(&password)?;
    let created_at = now();
    let result = sqlx::query("INSERT INTO users (username, password_hash, created_at) VALUES ($1, $2, $3) ON CONFLICT (username) DO NOTHING")
        .bind(&username)
        .bind(encoded)
        .bind(created_at)
        .execute(&state.db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::conflict("Det brugernavn er allerede i brug."));
    }
    issue_session(&state, &username).await
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    let username = payload.username.trim().to_ascii_lowercase();
    if username.is_empty() || payload.password.is_empty() {
        return Err(ApiError::bad_request("Skriv både brugernavn og adgangskode."));
    }
    let user = sqlx::query_as::<_, UserCredential>(
        "SELECT username, password_hash FROM users WHERE username = $1",
    )
    .bind(&username)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(ApiError::unauthorized)?;

    if !verify_password(&payload.password, &user.password_hash) {
        return Err(ApiError::unauthorized());
    }
    issue_session(&state, &user.username).await
}

pub async fn authenticate(state: &AppState, headers: &HeaderMap) -> Result<String, ApiError> {
    let header = headers.get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(ApiError::unauthorized)?;
    let token = header.strip_prefix("Bearer ").ok_or_else(ApiError::unauthorized)?;
    authenticate_token(state, token).await
}

pub async fn authenticate_token(state: &AppState, token: &str) -> Result<String, ApiError> {
    if token.len() < 32 || token.len() > 256 {
        return Err(ApiError::unauthorized());
    }
    let user = sqlx::query_scalar::<_, String>(
        "SELECT username FROM sessions WHERE token_hash = $1 AND expires_at > $2",
    )
    .bind(token_hash(token))
    .bind(now())
    .fetch_optional(&state.db)
    .await?;
    user.ok_or_else(ApiError::unauthorized)
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let header = headers.get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(ApiError::unauthorized)?;
    let token = header.strip_prefix("Bearer ").ok_or_else(ApiError::unauthorized)?;
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(token_hash(token))
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
