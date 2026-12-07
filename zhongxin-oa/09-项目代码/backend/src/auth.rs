use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{
        SaltString,
        rand_core::{OsRng, RngCore},
    },
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;

use crate::{
    AppState,
    api::{ApiError, ApiResult, id, required},
    providers,
};

pub(crate) const PERMISSIONS: [(&str, &str, &str, &str); 12] = [
    (
        "users",
        "用户管理",
        "管理",
        "新增、启停或编辑客户成员及个人章",
    ),
    ("flows", "流程管理", "管理", "配置、发布和启停客户流程"),
    (
        "enterprise",
        "企业管理",
        "协作",
        "为当前客户合资格成员分配项目及办理授权企业业务",
    ),
    (
        "projects",
        "项目办理",
        "协作",
        "办理有权访问的项目及发起审批",
    ),
    (
        "invited",
        "受邀审批",
        "审批",
        "办理本人已接受且仍有效的邀请审批",
    ),
    (
        "ledger_phone",
        "台账查看手机号码",
        "审批",
        "在授权审批记录获准展示处查看手机号",
    ),
    (
        "ledger_employee_no",
        "台账查看工号",
        "审批",
        "在授权审批记录获准展示处查看工号",
    ),
    (
        "knowledge_read",
        "知识查阅",
        "资料",
        "查看已发布且有权访问的知识资料",
    ),
    (
        "knowledge_write",
        "知识维护",
        "资料",
        "新增和维护有权访问的知识草稿",
    ),
    (
        "disclosure_write",
        "披露报告编制",
        "资料",
        "编制有权访问的披露报告",
    ),
    (
        "disclosure_read",
        "披露报告接收",
        "资料",
        "查看发送给本人的报告",
    ),
    (
        "audit_read",
        "受托审计查阅",
        "资料",
        "查阅有效委托范围内的资料",
    ),
];

#[derive(Clone, FromRow)]
pub(crate) struct User {
    pub id: String,
    pub customer_id: Option<String>,
    pub username: String,
    pub name: String,
    pub phone: String,
    pub role: String,
    pub active: bool,
    pub seal_text: String,
    pub must_change_password: bool,
    password_hash: String,
}

impl User {
    pub(crate) fn value(&self, must_change_password: bool) -> Value {
        json!({
            "id":self.id, "customerId":self.customer_id, "username":self.username, "name":self.name,
            "phone":self.phone, "role":self.role, "active":self.active, "sealText":self.seal_text,
            "mustChangePassword":must_change_password
        })
    }
}

pub(crate) struct Actor {
    pub id: String,
    pub name: String,
    pub role: String,
    pub customer_id: String,
    pub permissions: Vec<String>,
    pub token_hash: String,
}

impl Actor {
    pub(crate) fn has(&self, permission: &str) -> bool {
        self.permissions.iter().any(|key| key == permission)
    }

    pub(crate) fn require(&self, permission: &str) -> Result<(), ApiError> {
        if self.has(permission) {
            Ok(())
        } else {
            Err(ApiError::forbidden())
        }
    }

    pub(crate) fn is_admin(&self) -> bool {
        matches!(self.role.as_str(), "hq_admin" | "customer_admin")
    }
}

#[derive(FromRow)]
struct SignedIn {
    #[sqlx(flatten)]
    user: User,
    phone_verified: bool,
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me))
        .route("/auth/password", post(login_password))
        .route("/auth/sms/challenges", post(send_code))
        .route("/auth/sms/verify", post(verify_code))
        .route("/auth/demo", post(login_demo))
        .route("/auth/demo-accounts", get(demo_accounts))
        .route("/auth/logout", post(logout))
        .route("/auth/change-password", post(change_password))
}

fn token(headers: &HeaderMap) -> Option<&str> {
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        return value
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")
            .filter(|token| !token.is_empty());
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|entry| entry.trim().strip_prefix("oai_session="))
}

pub(crate) fn protect_origin(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    if headers.contains_key(header::AUTHORIZATION) {
        return Ok(());
    }
    let fetch_site = headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok());
    if fetch_site == Some("cross-site") {
        return Err(ApiError::forbidden());
    }
    if let Some(origin) = headers.get(header::ORIGIN) {
        let origin = origin.to_str().map_err(|_| ApiError::forbidden())?;
        let allowed_host = headers
            .get(header::HOST)
            .and_then(|value| value.to_str().ok());
        let direct = origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"));
        if !(allowed_host.is_some() && allowed_host == direct)
            && state
                .web_origin
                .as_deref()
                .is_none_or(|allowed| allowed != origin)
        {
            return Err(ApiError::forbidden());
        }
    }
    Ok(())
}

async fn session(state: &AppState, headers: &HeaderMap) -> Result<(SignedIn, String), ApiError> {
    let secret = token(headers)
        .filter(|secret| secret.len() < 200)
        .ok_or_else(ApiError::unauthorized)?;
    let token_hash = hash_token(secret);
    let user = sqlx::query_as::<_, SignedIn>(
        "SELECT u.*,s.phone_verified FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=$1 AND s.expires_at>now() AND u.active",
    ).bind(&token_hash).fetch_optional(&state.pool).await?.ok_or_else(ApiError::unauthorized)?;
    Ok((user, token_hash))
}

pub(crate) async fn scope(
    state: &AppState,
    headers: &HeaderMap,
    customer_id: &str,
) -> Result<Actor, ApiError> {
    let (signed_in, token_hash) = session(state, headers).await?;
    let user = signed_in.user;
    if user.must_change_password && !signed_in.phone_verified {
        return Err(ApiError::forbidden());
    }
    if user.role == "hq_admin" {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM customers WHERE id=$1)")
            .bind(customer_id)
            .fetch_one(&state.pool)
            .await?;
        if !exists {
            return Err(ApiError::not_found());
        }
    } else if user.customer_id.as_deref() != Some(customer_id) {
        return Err(ApiError::forbidden());
    }
    let permissions = permissions(&state.pool, &user, customer_id).await?;
    Ok(Actor {
        id: user.id,
        name: user.name,
        role: user.role,
        customer_id: customer_id.to_string(),
        permissions,
        token_hash,
    })
}

pub(crate) async fn permissions(
    pool: &PgPool,
    user: &User,
    customer_id: &str,
) -> Result<Vec<String>, ApiError> {
    if user.role == "hq_admin" {
        return Ok(PERMISSIONS.iter().map(|item| item.0.to_owned()).collect());
    }
    let mut granted: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT unnest(r.permissions) FROM roles r JOIN user_roles ur USING(customer_id) WHERE ur.role_id=r.id AND r.customer_id=$1 AND ur.user_id=$2",
    ).bind(customer_id).bind(&user.id).fetch_all(pool).await?;
    if user.role == "customer_admin" {
        granted.extend(
            ["users", "flows", "enterprise", "projects"]
                .into_iter()
                .map(String::from),
        );
    }
    granted.sort_unstable();
    granted.dedup();
    Ok(granted)
}

#[derive(FromRow)]
struct Customer {
    id: String,
    name: String,
}

async fn profile(pool: &PgPool, user: &User, verified: bool) -> Result<Value, ApiError> {
    let customers = sqlx::query_as::<_, Customer>(
        "SELECT id,name FROM customers WHERE $1 OR id=$2 ORDER BY id",
    )
    .bind(user.role == "hq_admin")
    .bind(&user.customer_id)
    .fetch_all(pool)
    .await?;
    let mut grants = BTreeMap::new();
    for customer in &customers {
        grants.insert(
            customer.id.clone(),
            permissions(pool, user, &customer.id).await?,
        );
    }
    let active_grants = user
        .customer_id
        .as_ref()
        .and_then(|customer_id| grants.get(customer_id))
        .or_else(|| grants.values().next());
    Ok(json!({
        "user":user.value(user.must_change_password && !verified),
        "customers":customers.iter().map(|entry| json!({"id":entry.id,"name":entry.name})).collect::<Vec<_>>(),
        "permissions":active_grants.cloned().unwrap_or_default(),
        "permissionsByCustomer":grants
    }))
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult {
    let (signed_in, _) = session(&state, &headers).await?;
    Ok(Json(
        profile(&state.pool, &signed_in.user, signed_in.phone_verified).await?,
    ))
}

fn hash_token(secret: &str) -> String {
    format!("{:x}", Sha256::digest(secret))
}

pub(crate) async fn hash_password(password: String) -> Result<String, ApiError> {
    if !(8..=128).contains(&password.chars().count()) {
        return Err(ApiError::bad("密码长度须为 8 至 128 个字符"));
    }
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|hash| hash.to_string())
            .map_err(|_| ApiError::internal())
    })
    .await
    .map_err(|_| ApiError::internal())?
}

fn cookie(state: &AppState, secret: &str, lifetime: usize) -> Result<HeaderValue, ApiError> {
    let secure = if state.demo { "" } else { "; Secure" };
    let value =
        format!("oai_session={secret}; Path=/; Max-Age={lifetime}; HttpOnly; SameSite=Lax{secure}");
    HeaderValue::from_str(&value).map_err(|_| ApiError::internal())
}

async fn issue_session(
    state: &AppState,
    headers: &HeaderMap,
    user: &User,
    verified: bool,
) -> Result<Response, ApiError> {
    let secret = format!("{}{}", id(), id());
    let token_hash = hash_token(&secret);
    let mut transaction = state.pool.begin().await?;
    let current: User = sqlx::query_as("SELECT * FROM users WHERE id=$1 AND active FOR SHARE")
        .bind(&user.id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or_else(ApiError::unauthorized)?;
    if current.phone != user.phone || current.password_hash != user.password_hash {
        return Err(ApiError::unauthorized());
    }
    if let Some(old_hash) = token(headers).map(hash_token) {
        sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
            .bind(&old_hash)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("DELETE FROM devices WHERE session_hash=$1 AND user_id<>$2")
            .bind(&old_hash)
            .bind(&user.id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("UPDATE devices SET session_hash=$2 WHERE session_hash=$1 AND user_id=$3")
            .bind(&old_hash)
            .bind(&token_hash)
            .bind(&user.id)
            .execute(&mut *transaction)
            .await?;
    }
    sqlx::query("INSERT INTO sessions(token_hash,user_id,phone_verified,expires_at) VALUES($1,$2,$3,now()+interval '7 days')")
        .bind(&token_hash).bind(&user.id).bind(verified).execute(&mut *transaction).await?;
    transaction.commit().await?;
    let mut result = profile(&state.pool, &current, verified).await?;
    result["token"] = json!(secret);
    Ok((
        [(header::SET_COOKIE, cookie(state, &secret, 7 * 24 * 3600)?)],
        Json(result),
    )
        .into_response())
}

#[derive(Deserialize)]
struct LoginPassword {
    username: String,
    password: String,
}

async fn login_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<LoginPassword>,
) -> Result<Response, ApiError> {
    let username = required(&input.username, "用户名", 80)?.to_lowercase();
    if input.password.len() > 512 {
        return Err(ApiError::unauthorized());
    }
    check_limit(&state.pool, &format!("password:{username}"), 8, 300).await?;
    let found: Option<(String, String)> =
        sqlx::query_as("SELECT id,password_hash FROM users WHERE lower(username)=$1 AND active")
            .bind(username)
            .fetch_optional(&state.pool)
            .await?;
    let hash = found
        .as_ref()
        .map(|(_, hash)| hash.clone())
        .unwrap_or_else(|| state.dummy_password.clone());
    let valid = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|stored| {
            Argon2::default()
                .verify_password(input.password.as_bytes(), &stored)
                .is_ok()
        })
    })
    .await
    .map_err(|_| ApiError::internal())?;
    let (id, original_hash) = found.filter(|_| valid).ok_or_else(ApiError::unauthorized)?;
    let user: User =
        sqlx::query_as("SELECT * FROM users WHERE id=$1 AND active AND password_hash=$2")
            .bind(id)
            .bind(original_hash)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(ApiError::unauthorized)?;
    issue_session(&state, &headers, &user, false).await
}

async fn check_limit(pool: &PgPool, key: &str, max: i32, seconds: i32) -> Result<(), ApiError> {
    let attempts: i32 = sqlx::query_scalar(
        "INSERT INTO auth_throttles(key,since,attempts) VALUES($1,now(),1) ON CONFLICT(key) DO UPDATE SET
         since=CASE WHEN auth_throttles.since<=now()-make_interval(secs=>$2) THEN now() ELSE auth_throttles.since END,
         attempts=CASE WHEN auth_throttles.since<=now()-make_interval(secs=>$2) THEN 1 ELSE least(auth_throttles.attempts+1,1000) END RETURNING attempts",
    ).bind(key).bind(seconds).fetch_one(pool).await?;
    if attempts > max {
        Err(ApiError::limited())
    } else {
        Ok(())
    }
}

pub(crate) fn normalize_phone(input: &str) -> Result<String, ApiError> {
    let phone: String = input
        .trim()
        .chars()
        .filter(|item| !matches!(item, ' ' | '-' | '(' | ')'))
        .collect();
    let number = phone
        .strip_prefix("+86")
        .or_else(|| phone.strip_prefix("0086"))
        .unwrap_or(&phone);
    if number.len() == 11
        && number.starts_with('1')
        && number.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Ok(number.to_owned());
    }
    if let Some(international) = phone.strip_prefix('+') {
        if (8..=15).contains(&international.len())
            && international.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Ok(phone);
        }
    }
    Err(ApiError::bad("请输入有效手机号"))
}

#[derive(Deserialize)]
struct PhoneRequest {
    phone: String,
}

#[derive(Deserialize)]
struct VerifyRequest {
    phone: String,
    code: String,
}

fn otp_digest(state: &AppState, phone: &str, code: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(state.otp_key.as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(format!("oai:sms:login:{phone}:{code}").as_bytes());
    mac
}

async fn send_code(State(state): State<AppState>, Json(input): Json<PhoneRequest>) -> ApiResult {
    let phone = normalize_phone(&input.phone)?;
    if !state.demo && !providers::sms_configured() {
        return Err(ApiError::unavailable("短信服务尚未配置"));
    }
    check_limit(&state.pool, &format!("otp-send:{phone}"), 1, 60).await?;
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE phone=$1 AND active)")
            .bind(&phone)
            .fetch_one(&state.pool)
            .await?;
    if !known {
        return Ok(Json(json!({"ok":true,"expiresIn":300})));
    }
    let code = format!(
        "{:06}",
        u64::from(OsRng.next_u32()) * 1_000_000 / (u64::from(u32::MAX) + 1)
    );
    let digest = otp_digest(&state, &phone, &code).finalize().into_bytes();
    let hash = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    sqlx::query(
        "INSERT INTO otp_challenges(phone,code_hash,issued_at,expires_at) VALUES($1,$2,now(),now()+interval '5 minutes')
         ON CONFLICT(phone) DO UPDATE SET code_hash=$2,issued_at=now(),expires_at=now()+interval '5 minutes',attempts=0,consumed=false",
    ).bind(&phone).bind(&hash).execute(&state.pool).await?;
    if providers::sms_configured() {
        if providers::send_sms(&phone, &code).await.is_err() {
            sqlx::query("DELETE FROM otp_challenges WHERE phone=$1 AND code_hash=$2")
                .bind(&phone)
                .bind(hash)
                .execute(&state.pool)
                .await?;
            tracing::warn!("SMS delivery failed");
            return Err(ApiError::unavailable("短信发送失败，请稍后重试"));
        }
    }
    let mut result = json!({"ok":true,"expiresIn":300});
    if state.demo {
        result["demoCode"] = json!(code);
    }
    Ok(Json(result))
}

async fn verify_code(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<VerifyRequest>,
) -> Result<Response, ApiError> {
    let phone = normalize_phone(&input.phone)?;
    if input.code.len() != 6 || !input.code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ApiError::bad("请输入六位验证码"));
    }
    check_limit(&state.pool, &format!("otp-verify:{phone}"), 10, 300).await?;
    let mut transaction = state.pool.begin().await?;
    let existing: Option<String> = sqlx::query_scalar(
        "UPDATE otp_challenges SET attempts=attempts+1 WHERE phone=$1 AND expires_at>now() AND NOT consumed AND attempts<5 RETURNING code_hash",
    ).bind(&phone).fetch_optional(&mut *transaction).await?;
    let Some(hash) = existing else {
        return Err(ApiError::bad("验证码无效或已过期，请重新申请"));
    };
    let received: Vec<u8> = (0..hash.len())
        .step_by(2)
        .filter_map(|index| {
            hash.get(index..index + 2)
                .and_then(|value| u8::from_str_radix(value, 16).ok())
        })
        .collect();
    if otp_digest(&state, &phone, &input.code)
        .verify_slice(&received)
        .is_err()
    {
        transaction.commit().await?;
        return Err(ApiError::bad("验证码无效或已过期，请重新申请"));
    }
    sqlx::query("UPDATE otp_challenges SET consumed=true WHERE phone=$1")
        .bind(&phone)
        .execute(&mut *transaction)
        .await?;
    let user: User = sqlx::query_as("SELECT * FROM users WHERE phone=$1 AND active")
        .bind(phone)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or_else(ApiError::unauthorized)?;
    transaction.commit().await?;
    issue_session(&state, &headers, &user, true).await
}

#[derive(Deserialize)]
struct DemoRequest {
    username: String,
}

pub(crate) const DEMO_IDS: [&str; 5] = [
    "hq-admin",
    "bj-linyuan",
    "bj-lucheng",
    "bj-zhouning",
    "sh-admin",
];

async fn demo_accounts(State(state): State<AppState>) -> ApiResult {
    if !state.demo {
        return Err(ApiError::not_found());
    }
    let users: Vec<(String,String,Option<String>,String,Option<String>)> = sqlx::query_as(
        "SELECT u.username,u.name,u.customer_id,u.role,c.name FROM users u LEFT JOIN customers c ON c.id=u.customer_id
         WHERE u.id=ANY($1) AND u.active ORDER BY u.customer_id NULLS FIRST,u.username",
    )
        .bind(DEMO_IDS.as_slice()).fetch_all(&state.pool).await?;
    Ok(Json(
        json!({"items":users.iter().map(|(username,name,customer_id,role,customer_name)| json!({
        "username":username,"name":name,"customerId":customer_id,"customerName":customer_name,"role":role
    })).collect::<Vec<_>>()}),
    ))
}

async fn login_demo(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<DemoRequest>,
) -> Result<Response, ApiError> {
    if !state.demo {
        return Err(ApiError::not_found());
    }
    let user: User = sqlx::query_as(
        "SELECT * FROM users WHERE id=ANY($1) AND lower(username)=lower($2) AND active",
    )
    .bind(DEMO_IDS.as_slice())
    .bind(input.username)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::unauthorized)?;
    issue_session(&state, &headers, &user, true).await
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    if let Some(secret) = token(&headers) {
        let session_hash = hash_token(secret);
        let mut tx = state.pool.begin().await?;
        sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
            .bind(&session_hash)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM devices WHERE session_hash=$1")
            .bind(&session_hash)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok((
        [(header::SET_COOKIE, cookie(&state, "", 0)?)],
        Json(json!({"ok":true})),
    )
        .into_response())
}

#[derive(Deserialize)]
struct NewPassword {
    password: String,
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NewPassword>,
) -> ApiResult {
    let (signed_in, session_hash) = session(&state, &headers).await?;
    let hash = hash_password(input.password).await?;
    let mut tx = state.pool.begin().await?;
    let user: User = sqlx::query_as(
        "UPDATE users SET password_hash=$1,must_change_password=false WHERE id=$2 AND active AND password_hash=$3
         AND EXISTS(SELECT 1 FROM sessions WHERE token_hash=$4 AND expires_at>now()) RETURNING *",
    )
    .bind(hash)
    .bind(&signed_in.user.id)
    .bind(&signed_in.user.password_hash)
    .bind(&session_hash)
    .fetch_optional(&mut *tx).await?.ok_or_else(ApiError::unauthorized)?;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1 AND token_hash<>$2")
        .bind(&signed_in.user.id)
        .bind(&session_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM devices WHERE user_id=$1 AND session_hash<>$2")
        .bind(&signed_in.user.id)
        .bind(&session_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE sessions SET phone_verified=false WHERE token_hash=$1")
        .bind(&session_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(profile(&state.pool, &user, false).await?))
}

#[cfg(test)]
mod postgres_tests {
    use super::*;
    use reqwest::{Client, StatusCode};
    use sqlx::postgres::PgPoolOptions;

    #[tokio::test]
    #[ignore = "requires an isolated PostgreSQL database in OAI_TEST_DATABASE_URL"]
    async fn temporary_password_and_sms_sessions_enforce_account_scope() {
        let pool = PgPoolOptions::new()
            .connect(&std::env::var("OAI_TEST_DATABASE_URL").unwrap())
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        let state = AppState {
            pool,
            uploads: std::env::temp_dir(),
            demo: true,
            web_origin: None,
            otp_key: id(),
            dummy_password: hash_password(id()).await.unwrap(),
        };
        crate::seed::run(&state).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let server =
            tokio::spawn(async { axum::serve(listener, crate::app(state)).await.unwrap() });
        let client = Client::new();
        let post = |path: &str| client.post(format!("{base}/{path}"));
        let get = |path: &str| client.get(format!("{base}/{path}"));
        let members = "customers/beijing/members";
        assert_eq!(
            get(members).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let admin: Value = post("auth/demo")
            .json(&json!({"username":"admin"}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let username = format!("qa-{}", id());
        let phone = format!("198{:08}", OsRng.next_u32() % 100_000_000);
        let user: Value = post("customers/beijing/users")
            .bearer_auth(admin["token"].as_str().unwrap())
            .json(&json!({"username":username,"name":"测试员工","phone":phone}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let initial: Value = post("auth/password")
            .json(&json!({"username":username,"password":user["temporaryPassword"]}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let initial_token = initial["token"].as_str().unwrap();
        assert_eq!(initial["user"]["mustChangePassword"], true);
        assert_eq!(
            get(members)
                .bearer_auth(initial_token)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        post("auth/change-password")
            .bearer_auth(initial_token)
            .json(&json!({"password":id()}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        let member_list: Value = get(members)
            .bearer_auth(initial_token)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let member = |id| {
            member_list["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["id"] == id)
                .unwrap()
        };
        assert_eq!(member("bj-linyuan")["projectEligible"], true);
        assert_eq!(member("bj-zhouning")["projectEligible"], true);
        assert_eq!(
            member(user["id"].as_str().unwrap())["projectEligible"],
            false
        );
        assert_eq!(
            get("customers/shanghai/members")
                .bearer_auth(initial_token)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let challenge: Value = post("auth/sms/challenges")
            .json(&json!({"phone":format!("+86{phone}")}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let verify = || {
            post("auth/sms/verify")
                .json(&json!({"phone":phone,"code":challenge["demoCode"]}))
                .send()
        };
        verify().await.unwrap().error_for_status().unwrap();
        assert_eq!(verify().await.unwrap().status(), StatusCode::BAD_REQUEST);
        server.abort();
    }

    #[tokio::test]
    #[ignore = "requires an isolated PostgreSQL database in OAI_TEST_DATABASE_URL"]
    async fn push_binding_survives_expiration_and_is_revoked_at_logout() {
        let pool = PgPoolOptions::new()
            .connect(&std::env::var("OAI_TEST_DATABASE_URL").unwrap())
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        let state = AppState {
            pool: pool.clone(),
            uploads: std::env::temp_dir(),
            demo: true,
            web_origin: None,
            otp_key: id(),
            dummy_password: hash_password(id()).await.unwrap(),
        };
        crate::seed::run(&state).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let server =
            tokio::spawn(async { axum::serve(listener, crate::app(state)).await.unwrap() });
        let client = Client::new();
        let login: Value = client
            .post(format!("{base}/auth/demo"))
            .json(&json!({"username":"bj.lucheng"}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = login["token"].as_str().unwrap();
        let device_token = id();
        client
            .post(format!("{base}/customers/beijing/devices"))
            .bearer_auth(token)
            .json(&json!({"token":device_token,"platform":"android"}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        sqlx::query("UPDATE sessions SET expires_at=now()-interval '1 minute' WHERE token_hash=$1")
            .bind(hash_token(token))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM sessions WHERE token_hash=$1 AND expires_at<now()")
            .bind(hash_token(token))
            .execute(&pool)
            .await
            .unwrap();
        let mut tx = pool.begin().await.unwrap();
        crate::notifications::enqueue(
            &mut tx,
            "beijing",
            "bj-lucheng",
            None,
            "提醒",
            "会话到期后已有绑定仍有效",
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let queued: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM push_outbox WHERE device_token=$1)")
                .bind(&device_token)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(queued);
        client
            .post(format!("{base}/auth/logout"))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM devices WHERE token=$1)")
                .bind(&device_token)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(!exists);
        let replacement: Value = client
            .post(format!("{base}/auth/demo"))
            .json(&json!({"username":"bj.lucheng"}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let replacement_token = replacement["token"].as_str().unwrap();
        let endpoint = format!("{base}/customers/beijing/devices");
        client
            .post(&endpoint)
            .bearer_auth(replacement_token)
            .json(&json!({"token":device_token,"platform":"android"}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        client
            .delete(&endpoint)
            .bearer_auth(replacement_token)
            .json(&json!({"token":device_token}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM devices WHERE token=$1)")
                .bind(&device_token)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(!exists);
        server.abort();
    }
}
