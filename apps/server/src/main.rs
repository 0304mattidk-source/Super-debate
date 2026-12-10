mod auth;
mod error;
mod hub;
mod rooms;
mod state;
mod websocket;

use std::{collections::HashSet, env, time::Duration};
use axum::{Router, routing::{get, post, patch, delete}};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;
use crate::state::AppState;

async fn health() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({"status": "ok", "service": "super-debate-api"}))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let database_url = env::var("DATABASE_URL").map_err(|_| {
        std::io::Error::other(
            "DATABASE_URL mangler. Opret en PostgreSQL-database og angiv forbindelsesstrengen.",
        )
    })?;
    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(15))
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&db).await?;
    tracing::info!("PostgreSQL-forbindelse oprettet, migrationer gennemført");

    let admins: HashSet<String> = env::var("ADMIN_USERNAMES")
        .unwrap_or_default()
        .split(',')
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    tracing::info!(admin_count = admins.len(), "Administrator accounts loaded from ADMIN_USERNAMES");

    let state = AppState {
        db: db.clone(),
        hub: hub::Hub::default(),
        invite_code: env::var("INVITE_CODE").unwrap_or_default(),
        admins,
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/auth/signup", post(auth::signup))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/bootstrap", get(rooms::bootstrap))
        .route("/api/events", get(websocket::events))
        .route("/api/friends/request", post(rooms::request_friend))
        .route("/api/friends/respond", post(rooms::decide_friend))
        .route("/api/rooms/group", post(rooms::create_group))
        .route("/api/rooms/{room_id}/messages", post(rooms::send_message))
        .route("/api/messages/{message_id}", patch(rooms::edit_message).delete(rooms::delete_message))
        .route("/api/messages/{message_id}/reactions", post(rooms::toggle_reaction))
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    let sweep_pool = db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            let now = chrono::Utc::now().timestamp();
            match sqlx::query("DELETE FROM messages WHERE expires_at <= $1")
                .bind(now)
                .execute(&sweep_pool)
                .await
            {
                Ok(result) if result.rows_affected() > 0 => {
                    tracing::info!(deleted = result.rows_affected(), "Expired messages permanently deleted");
                }
                Ok(_) => {}
                Err(error) => tracing::error!(error = %error, "Could not delete expired messages"),
            }
            let _ = sqlx::query("DELETE FROM sessions WHERE expires_at <= $1")
                .bind(now)
                .execute(&sweep_pool)
                .await;
        }
    });

    let port: u16 = env::var("PORT").unwrap_or_else(|_| "10000".to_owned()).parse()?;
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(port, "Super Debate API is ready");
    axum::serve(listener, app).await?;
    Ok(())
}
