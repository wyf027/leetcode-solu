use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use std::time::Duration;

use crate::{
    AppState,
    api::{ApiError, ApiResult, id, required},
    auth::scope,
    business, providers,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/customers/{customer}/notifications", get(inbox))
        .route(
            "/customers/{customer}/notifications/{id}/read",
            post(mark_read),
        )
        .route(
            "/customers/{customer}/devices",
            post(register_device).delete(revoke_device),
        )
}

pub(crate) async fn enqueue(
    connection: &mut PgConnection,
    customer: &str,
    user: &str,
    approval: Option<(&str, Option<i32>)>,
    title: &str,
    body: &str,
) -> Result<(), ApiError> {
    let notice = id();
    let (approval_id, position) =
        approval.map_or((None, None), |(id, position)| (Some(id), position));
    sqlx::query("INSERT INTO notifications(id,customer_id,user_id,approval_id,position,title,body) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(&notice).bind(customer).bind(user).bind(approval_id).bind(position).bind(title).bind(body)
        .execute(&mut *connection).await?;
    sqlx::query(
        "INSERT INTO push_outbox(notification_id,device_token)
        SELECT $1,d.token FROM devices d JOIN users u ON u.id=d.user_id
        WHERE d.user_id=$2 AND d.platform IN ('ios','android') AND u.active",
    )
    .bind(notice)
    .bind(user)
    .execute(connection)
    .await?;
    Ok(())
}

#[derive(FromRow)]
struct Notice {
    id: String,
    title: String,
    body: String,
    approval_id: Option<String>,
    is_read: bool,
    created_at: DateTime<Utc>,
}

async fn inbox(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let notices:Vec<Notice>=sqlx::query_as(
        "SELECT id,title,body,approval_id,is_read,created_at FROM notifications WHERE customer_id=$1 AND user_id=$2 ORDER BY created_at DESC,id LIMIT 100",
    ).bind(customer).bind(&actor.id).fetch_all(&state.pool).await?;
    Ok(Json(json!({"items":notices.iter().map(|notice| json!({
        "id":notice.id,"title":notice.title,"body":notice.body,"approvalId":notice.approval_id,"read":notice.is_read,"createdAt":notice.created_at,
    })).collect::<Vec<_>>()})))
}

async fn mark_read(
    State(state): State<AppState>,
    Path((customer, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let affected = sqlx::query(
        "UPDATE notifications SET is_read=true WHERE customer_id=$1 AND user_id=$2 AND id=$3",
    )
    .bind(customer)
    .bind(&actor.id)
    .bind(id)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(ApiError::not_found());
    }
    Ok(Json(json!({"ok":true})))
}

#[derive(Deserialize)]
struct Device {
    token: String,
    platform: String,
}

async fn register_device(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Device>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let platform = input.platform.to_ascii_lowercase();
    if !matches!(platform.as_str(), "ios" | "android" | "web") {
        return Err(ApiError::bad("设备平台无效"));
    }
    let token = device_token(&input.token)?;
    let mut tx = state.pool.begin().await?;
    let active: Option<bool> = sqlx::query_scalar("SELECT active FROM users WHERE id=$1 FOR SHARE")
        .bind(&actor.id)
        .fetch_optional(&mut *tx)
        .await?;
    let session: Option<String> = sqlx::query_scalar(
        "SELECT token_hash FROM sessions WHERE token_hash=$1 AND user_id=$2 AND expires_at>now() FOR SHARE",
    ).bind(&actor.token_hash).bind(&actor.id).fetch_optional(&mut *tx).await?;
    if active != Some(true) || session.is_none() {
        return Err(ApiError::unauthorized());
    }
    sqlx::query(
        "INSERT INTO devices(token,user_id,session_hash,platform) VALUES($1,$2,$3,$4)
        ON CONFLICT(token) DO UPDATE SET user_id=$2,session_hash=$3,platform=$4,updated_at=now()",
    )
    .bind(token)
    .bind(&actor.id)
    .bind(actor.token_hash)
    .bind(platform)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}

fn device_token(token: &str) -> Result<String, ApiError> {
    let token = required(token, "设备凭据", 2048)?;
    if token.len() > 2048 {
        return Err(ApiError::bad("设备凭据超出大小限制"));
    }
    Ok(token)
}

#[derive(Deserialize)]
struct RevokedDevice {
    token: String,
}

async fn revoke_device(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Json(input): Json<RevokedDevice>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    sqlx::query("DELETE FROM devices WHERE token=$1 AND user_id=$2")
        .bind(device_token(&input.token)?)
        .bind(&actor.id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({"ok":true})))
}

#[derive(FromRow)]
struct Delivery {
    notification_id: String,
    device_token: String,
    attempts: i32,
}

async fn dispatch(state: &AppState) -> Result<(), ApiError> {
    let deliveries: Vec<Delivery> = sqlx::query_as(
        "SELECT notification_id,device_token,attempts FROM push_outbox
         WHERE delivered_at IS NULL AND next_at<=now() ORDER BY next_at LIMIT 16",
    )
    .fetch_all(&state.pool)
    .await?;
    for delivery in deliveries {
        // A device can be rebound or revoked while the worker is processing earlier jobs.
        let payload:Option<(String,String,String,Option<String>)>=sqlx::query_as(
            "SELECT d.platform,n.title,n.body,n.approval_id
             FROM notifications n JOIN users u ON u.id=n.user_id
             JOIN devices d ON d.token=$2 AND d.user_id=n.user_id AND d.platform IN ('ios','android')
             LEFT JOIN approval_steps step ON step.approval_id=n.approval_id AND step.position=n.position
             WHERE n.id=$1 AND u.active AND (n.position IS NULL OR step.status='pending' AND step.approver_id=n.user_id)",
        ).bind(&delivery.notification_id).bind(&delivery.device_token).fetch_optional(&state.pool).await?;
        let sent = match payload {
            Some((platform, title, body, approval_id)) => providers::send_push(
                &delivery.device_token,
                &platform,
                &title,
                &body,
                approval_id.as_deref(),
            )
            .await
            .is_ok(),
            None => true,
        };
        if sent {
            sqlx::query("UPDATE push_outbox SET delivered_at=now() WHERE notification_id=$1 AND device_token=$2")
                .bind(delivery.notification_id).bind(delivery.device_token).execute(&state.pool).await?;
        } else {
            let backoff = 15 * (1_i32 << delivery.attempts.min(8));
            sqlx::query("UPDATE push_outbox SET attempts=least(attempts+1,1000),next_at=now()+make_interval(secs=>$3) WHERE notification_id=$1 AND device_token=$2")
                .bind(delivery.notification_id).bind(delivery.device_token).bind(backoff).execute(&state.pool).await?;
        }
    }
    Ok(())
}

pub(crate) async fn worker(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(15));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        if business::maintenance(&state).await.is_err() {
            tracing::warn!("business maintenance failed");
        }
        if providers::push_configured() && dispatch(&state).await.is_err() {
            tracing::warn!("push maintenance failed");
        }
        if sqlx::query("DELETE FROM sessions WHERE expires_at<=now()")
            .execute(&state.pool)
            .await
            .is_err()
        {
            tracing::warn!("session cleanup failed");
        }
        if sqlx::query("DELETE FROM auth_throttles WHERE since<=now()-interval '1 day'")
            .execute(&state.pool)
            .await
            .is_err()
        {
            tracing::warn!("auth rate-limit cleanup failed");
        }
        if sqlx::query("DELETE FROM otp_challenges WHERE expires_at<=now()-interval '1 day'")
            .execute(&state.pool)
            .await
            .is_err()
        {
            tracing::warn!("OTP cleanup failed");
        }
    }
}
