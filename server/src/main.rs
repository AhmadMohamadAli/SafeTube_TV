use anyhow::{Context, Result};
use argon2::{password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, SaltString}, Argon2, PasswordVerifier};
use axum::{
    extract::{State, Json},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::{SqliteConnectOptions, SqlitePoolOptions}, FromRow, SqlitePool};
use std::{env, net::SocketAddr, str::FromStr, sync::Arc};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    admin_token: Arc<String>,
    pin_hash: Arc<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct Video {
    id: i64,
    title: String,
    description: String,
    playback_url: String,
    thumbnail_url: String,
    duration_label: String,
}

#[derive(Deserialize)]
struct NewVideo {
    title: String,
    description: Option<String>,
    playback_url: String,
    thumbnail_url: Option<String>,
    duration_label: Option<String>,
}

#[derive(Deserialize)]
struct PinRequest {
    pin: String,
}

#[derive(Serialize)]
struct PinResponse {
    unlocked: bool,
}

#[derive(Serialize)]
struct VideoList {
    videos: Vec<Video>,
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status":"ok","service":"safetube-server"})))
}

async fn list_videos(State(state): State<AppState>) -> Result<Json<VideoList>, (StatusCode, String)> {
    let videos = sqlx::query_as::<_, Video>(
        "SELECT id, title, description, playback_url, thumbnail_url, duration_label FROM videos ORDER BY id DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal_error)?;
    Ok(Json(VideoList { videos }))
}

fn authorized(headers: &HeaderMap, expected: &str) -> bool {
    let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(token) = value.strip_prefix("Bearer ") else { return false; };
    // Compare fixed-length SHA-256 digests to avoid a simple early-exit string comparison.
    use sha2::{Digest, Sha256};
    let a = Sha256::digest(token.as_bytes());
    let b = Sha256::digest(expected.as_bytes());
    a.as_slice() == b.as_slice()
}

async fn create_video(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NewVideo>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    if !authorized(&headers, &state.admin_token) {
        return Err((StatusCode::UNAUTHORIZED, "Unauthorized".into()));
    }
    let title = input.title.trim();
    let playback_url = input.playback_url.trim();
    if title.is_empty() || playback_url.is_empty() || title.len() > 180 || playback_url.len() > 2048 {
        return Err((StatusCode::BAD_REQUEST, "title and playback_url are required and must be within limits".into()));
    }
    if !(playback_url.starts_with("https://") || playback_url.starts_with("http://")) {
        return Err((StatusCode::BAD_REQUEST, "playback_url must be an HTTP(S) URL".into()));
    }
    let result = sqlx::query(
        "INSERT INTO videos (title, description, playback_url, thumbnail_url, duration_label) VALUES (?, ?, ?, ?, ?)"
    )
    .bind(title)
    .bind(input.description.unwrap_or_default())
    .bind(playback_url)
    .bind(input.thumbnail_url.unwrap_or_default())
    .bind(input.duration_label.unwrap_or_default())
    .execute(&state.db)
    .await
    .map_err(internal_error)?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({"id":result.last_insert_rowid()}))))
}

async fn verify_pin(
    State(state): State<AppState>,
    Json(input): Json<PinRequest>,
) -> Result<Json<PinResponse>, (StatusCode, String)> {
    if input.pin.is_empty() || input.pin.len() > 32 {
        return Ok(Json(PinResponse { unlocked: false }));
    }
    let parsed = PasswordHash::new(&state.pin_hash)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "PIN verifier unavailable".into()))?;
    let unlocked = Argon2::default().verify_password(input.pin.as_bytes(), &parsed).is_ok();
    Ok(Json(PinResponse { unlocked }))
}

fn internal_error<E: std::fmt::Display>(err: E) -> (StatusCode, String) {
    tracing::error!("request failed: {err}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error".into())
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env::var("RUST_LOG").unwrap_or_else(|_| "info,tower_http=info".into()))
        .init();

    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:./data/safetube.db".into());
    let options = SqliteConnectOptions::from_str(&database_url)
        .context("invalid DATABASE_URL")?
        .create_if_missing(true);
    let db = SqlitePoolOptions::new().max_connections(5).connect_with(options).await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS videos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            playback_url TEXT NOT NULL,
            thumbnail_url TEXT NOT NULL DEFAULT '',
            duration_label TEXT NOT NULL DEFAULT ''
        )"
    ).execute(&db).await?;

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM videos").fetch_one(&db).await?;
    if count == 0 {
        sqlx::query("INSERT INTO videos (title, description, playback_url, thumbnail_url, duration_label) VALUES (?, ?, ?, ?, ?)")
            .bind("Your first licensed video")
            .bind("Add your own licensed stream through the admin API.")
            .bind("https://example.invalid/replace-with-your-own-stream.m3u8")
            .bind("")
            .bind("—")
            .execute(&db).await?;
    }

    let admin_token = env::var("ADMIN_TOKEN").unwrap_or_default();
    if admin_token.len() < 24 || admin_token.starts_with("REPLACE_") {
        anyhow::bail!("Set ADMIN_TOKEN in .env to a unique secret of at least 24 characters.");
    }
    let parental_pin = env::var("PARENTAL_PIN").unwrap_or_default();
    if parental_pin.len() < 4 || parental_pin.len() > 32 {
        anyhow::bail!("Set PARENTAL_PIN in .env to 4–32 characters.");
    }
    let salt = SaltString::generate(&mut OsRng);
    let pin_hash = Argon2::default().hash_password(parental_pin.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!("could not hash parental PIN: {e}"))?
        .to_string();

    let state = AppState { db, admin_token: Arc::new(admin_token), pin_hash: Arc::new(pin_hash) };
    let cors_origin = env::var("CORS_ALLOW_ORIGIN").unwrap_or_else(|_| "*".into());
    let cors = if cors_origin == "*" {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(cors_origin.parse::<HeaderValue>().context("invalid CORS_ALLOW_ORIGIN")?)
            .allow_methods([axum::http::Method::GET, axum::http::Method::POST, axum::http::Method::OPTIONS])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/videos", get(list_videos))
        .route("/api/admin/videos", post(create_video))
        .route("/api/parental/verify", post(verify_pin))
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:5055".into()).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("SafeTube API listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
