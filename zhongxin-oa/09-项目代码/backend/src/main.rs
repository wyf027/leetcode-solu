mod admin;
mod api;
mod auth;
mod business;
mod files;
mod notifications;
mod providers;
mod seed;
mod workflow;

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{Method, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::path::PathBuf;

use crate::api::{ApiError, ApiResult};

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) pool: PgPool,
    pub(crate) uploads: PathBuf,
    demo: bool,
    web_origin: Option<String>,
    otp_key: String,
    dummy_password: String,
}

fn app(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/docs", get(api_docs))
        .merge(auth::routes())
        .merge(admin::routes())
        .merge(files::routes())
        .merge(workflow::routes())
        .merge(notifications::routes())
        .merge(business::routes())
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            request_policy,
        ))
        .with_state(state);
    Router::new().nest("/api/v1", api)
}

async fn request_policy(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if !matches!(
        request.method(),
        &Method::GET | &Method::HEAD | &Method::OPTIONS
    ) {
        if let Err(error) = auth::protect_origin(&state, request.headers()) {
            return error.into_response();
        }
    }
    let mut result = next.run(request).await;
    result
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(header::HeaderValue::from_static("no-store"));
    result
}

async fn not_found() -> ApiError {
    ApiError::not_found()
}

async fn health(State(state): State<AppState>) -> ApiResult {
    sqlx::query("SELECT 1").execute(&state.pool).await?;
    Ok(Json(json!({"ok":true})))
}

async fn api_docs() -> Json<serde_json::Value> {
    Json(json!({
        "service":"中信 OA 一期","version":"1","prefix":"/api/v1","customerPrefix":"/api/v1/customers/{customerId}",
        "authentication":{"browser":"同源 HttpOnly 会话","native":"Authorization: Bearer TOKEN"},
        "lists":"{items:[...]}","errors":"{error: 中文提示}",
        "auth":["GET /me","POST /auth/password","POST /auth/sms/challenges","POST /auth/sms/verify","POST /auth/change-password","POST /auth/logout"],
        "customer":["GET/POST /users","GET/PATCH /users/{id}","GET /members","GET /permissions","GET/POST /roles","PUT /users/{id}/roles","GET/POST /flows",
        "GET/PUT/PATCH /flows/{id}","POST /files","GET /files/{id}","GET/POST /approvals","GET /approvals/{id}",
        "POST /approvals/{id}/decision","POST /approvals/{id}/remind","GET /notifications","POST /notifications/{id}/read","POST/DELETE /devices",
        "GET/POST /clients","GET/POST /projects","GET/POST /contracts","GET/POST /schedules","GET/POST /contacts",
        "GET/POST /knowledge","GET/POST /reports","GET/POST /seals","GET /finance/overview"]
    }))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    if let Err(error) = run().await {
        tracing::error!(error=%error, "OAI startup failed");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let database_url =
        std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required".to_owned())?;
    let uploads = PathBuf::from(
        std::env::var("OAI_UPLOADS").map_err(|_| "OAI_UPLOADS is required".to_owned())?,
    );
    let bind = std::env::var("OAI_BIND").unwrap_or_else(|_| "127.0.0.1:8090".to_string());
    tokio::fs::create_dir_all(&uploads)
        .await
        .map_err(|_| "could not create upload directory".to_owned())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&uploads, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(|_| "could not set private upload directory permissions".to_owned())?;
    }
    let pool = PgPoolOptions::new()
        .max_connections(12)
        .connect(&database_url)
        .await
        .map_err(|_| "could not connect to PostgreSQL".to_owned())?;
    sqlx::migrate!()
        .run(&pool)
        .await
        .map_err(|error| format!("PostgreSQL migration failed: {error}"))?;
    let dummy_password = auth::hash_password(format!("{}{}", api::id(), api::id()))
        .await
        .map_err(|_| "password hashing unavailable".to_owned())?;
    let state = AppState {
        pool,
        uploads,
        demo: std::env::var("OAI_DEMO").as_deref() == Ok("1"),
        web_origin: std::env::var("OAI_WEB_ORIGIN").ok(),
        otp_key: std::env::var("OAI_OTP_KEY")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| format!("{}{}", api::id(), api::id())),
        dummy_password,
    };
    seed::run(&state)
        .await
        .map_err(|error| format!("could not provision OA data: {error:?}"))?;
    if state.demo {
        business::seed_demo(&state.pool)
            .await
            .map_err(|_| "could not provision demo business data".to_owned())?;
        workflow::seed_demo(&state)
            .await
            .map_err(|_| "could not provision demo approval data".to_owned())?;
    }
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .map_err(|_| "could not bind HTTP service".to_owned())?;
    tokio::spawn(notifications::worker(state.clone()));
    tracing::info!(address=%bind,"OAI API listening");
    axum::serve(listener, app(state))
        .await
        .map_err(|_| "HTTP server ended unexpectedly".to_owned())
}
