use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, put},
};
use serde::Deserialize;
use serde_json::json;
use sqlx::{FromRow, PgConnection};

use crate::{
    AppState,
    api::{ApiError, ApiResult, id, required},
    auth::{Actor, PERMISSIONS, User, hash_password, normalize_phone, scope},
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/customers/{customer}/members", get(members))
        .route("/customers/{customer}/users", get(users).post(create_user))
        .route(
            "/customers/{customer}/users/{id}",
            get(get_user).patch(edit_user).put(edit_user),
        )
        .route("/customers/{customer}/users/{id}/roles", put(assign_roles))
        .route("/customers/{customer}/permissions", get(permission_catalog))
        .route("/customers/{customer}/roles", get(roles).post(create_role))
        .route(
            "/customers/{customer}/roles/{id}",
            get(get_role).patch(edit_role).put(edit_role),
        )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MemberQuery {
    #[serde(default)]
    include_inactive: bool,
}

async fn members(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Query(query): Query<MemberQuery>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    if query.include_inactive && !actor.has("flows") && !actor.has("users") {
        return Err(ApiError::forbidden());
    }
    let members: Vec<(String,String,String,bool,bool)> = sqlx::query_as(
        "SELECT u.id,u.username,u.name,u.active,u.active AND (u.role='customer_admin' OR EXISTS (
            SELECT 1 FROM user_roles ur JOIN roles r ON (r.customer_id,r.id)=(ur.customer_id,ur.role_id)
            WHERE ur.customer_id=u.customer_id AND ur.user_id=u.id AND 'projects'=ANY(r.permissions)
         )) AS project_eligible
         FROM users u WHERE u.customer_id=$1 AND (u.active OR $2) ORDER BY u.active DESC,u.name,u.id",
    ).bind(customer).bind(query.include_inactive).fetch_all(&state.pool).await?;
    Ok(Json(
        json!({"items":members.iter().map(|(id,username,name,active,eligible)|
        json!({"id":id,"username":username,"name":name,"active":active,"projectEligible":eligible})
    ).collect::<Vec<_>>()}),
    ))
}

async fn users(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
) -> ApiResult {
    scope(&state, &headers, &customer).await?.require("users")?;
    let users: Vec<User> =
        sqlx::query_as("SELECT * FROM users WHERE customer_id=$1 ORDER BY active DESC,name,id")
            .bind(&customer)
            .fetch_all(&state.pool)
            .await?;
    let mut items = Vec::with_capacity(users.len());
    for user in users {
        items.push(user_json(&state, &customer, user).await?);
    }
    Ok(Json(json!({"items":items})))
}

async fn get_user(
    State(state): State<AppState>,
    Path((customer, user_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult {
    scope(&state, &headers, &customer).await?.require("users")?;
    let user: User = sqlx::query_as("SELECT * FROM users WHERE customer_id=$1 AND id=$2")
        .bind(&customer)
        .bind(user_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(user_json(&state, &customer, user).await?))
}

async fn user_json(
    state: &AppState,
    customer: &str,
    user: User,
) -> Result<serde_json::Value, ApiError> {
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT role_id FROM user_roles WHERE customer_id=$1 AND user_id=$2 ORDER BY role_id",
    )
    .bind(customer)
    .bind(&user.id)
    .fetch_all(&state.pool)
    .await?;
    let mut result = user.value(user.must_change_password);
    result["roleIds"] = json!(roles);
    Ok(result)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangeUser {
    username: Option<String>,
    name: Option<String>,
    phone: Option<String>,
    password: Option<String>,
    role: Option<String>,
    active: Option<bool>,
    seal_text: Option<String>,
}

fn check_role(actor: &Actor, role: &str) -> Result<(), ApiError> {
    match role {
        "employee" => Ok(()),
        "customer_admin" if actor.role == "hq_admin" => Ok(()),
        "customer_admin" => Err(ApiError::forbidden()),
        _ => Err(ApiError::bad("账号角色无效")),
    }
}

async fn audit(
    connection: &mut PgConnection,
    actor: &Actor,
    action: &str,
    subject: &str,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO admin_audit(customer_id,actor_id,action,subject_id) VALUES($1,$2,$3,$4)",
    )
    .bind(&actor.customer_id)
    .bind(&actor.id)
    .bind(action)
    .bind(subject)
    .execute(connection)
    .await?;
    Ok(())
}

async fn create_user(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Json(input): Json<ChangeUser>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    actor.require("users")?;
    let username = required(input.username.as_deref().unwrap_or(""), "用户名", 80)?;
    let name = required(input.name.as_deref().unwrap_or(""), "姓名", 80)?;
    let phone = normalize_phone(input.phone.as_deref().unwrap_or(""))?;
    let role = input.role.as_deref().unwrap_or("employee");
    check_role(&actor, role)?;
    let generated = input.password.is_none().then(id);
    let password = input
        .password
        .or_else(|| generated.clone())
        .ok_or_else(ApiError::internal)?;
    let hash = hash_password(password).await?;
    let user_id = id();
    let mut tx = state.pool.begin().await?;
    let user = sqlx::query_as::<_,User>(
        "INSERT INTO users(id,customer_id,username,name,phone,password_hash,role,seal_text) VALUES($1,$2,$3,$4,$5,$6,$7,$3) RETURNING *",
    ).bind(&user_id).bind(&customer).bind(username).bind(name).bind(phone).bind(hash).bind(role).fetch_one(&mut *tx).await?;
    audit(&mut tx, &actor, "user.create", &user_id).await?;
    tx.commit().await?;
    let mut response = user_json(&state, &customer, user).await?;
    if let Some(temporary_password) = generated {
        response["temporaryPassword"] = json!(temporary_password);
    }
    Ok(Json(response))
}

async fn edit_user(
    State(state): State<AppState>,
    Path((customer, user_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(input): Json<ChangeUser>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    actor.require("users")?;
    let mut tx = state.pool.begin().await?;
    let existing: User =
        sqlx::query_as("SELECT * FROM users WHERE customer_id=$1 AND id=$2 FOR UPDATE")
            .bind(&customer)
            .bind(&user_id)
            .fetch_one(&mut *tx)
            .await?;
    if actor.role != "hq_admin" && existing.role != "employee" && existing.id != actor.id {
        return Err(ApiError::forbidden());
    }
    if let Some(role) = &input.role {
        if role != &existing.role {
            check_role(&actor, role)?;
            if existing.role == "customer_admin" && actor.role != "hq_admin" {
                return Err(ApiError::forbidden());
            }
        }
    }
    if input.active == Some(false) && existing.id == actor.id {
        return Err(ApiError::bad("不能停用当前登录账号"));
    }
    let username = input
        .username
        .as_deref()
        .map(|value| required(value, "用户名", 80))
        .transpose()?;
    let name = input
        .name
        .as_deref()
        .map(|value| required(value, "姓名", 80))
        .transpose()?;
    let phone = input.phone.as_deref().map(normalize_phone).transpose()?;
    let seal_text = input
        .seal_text
        .as_deref()
        .map(|value| required(value, "个人章文字", 80))
        .transpose()?;
    let user: User = sqlx::query_as(
        "UPDATE users SET username=coalesce($3,username),name=coalesce($4,name),phone=coalesce($5,phone),role=coalesce($6,role),
         seal_text=coalesce($7,seal_text),active=coalesce($8,active) WHERE customer_id=$1 AND id=$2 RETURNING *",
    ).bind(&customer).bind(&user_id).bind(username).bind(name).bind(phone)
        .bind(input.role).bind(seal_text).bind(input.active).fetch_one(&mut *tx).await?;
    if !user.active || existing.phone != user.phone {
        sqlx::query("DELETE FROM sessions WHERE user_id=$1")
            .bind(&user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM devices WHERE user_id=$1")
            .bind(&user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM otp_challenges WHERE phone=$1 OR phone=$2")
            .bind(&existing.phone)
            .bind(&user.phone)
            .execute(&mut *tx)
            .await?;
    }
    audit(&mut tx, &actor, "user.change", &user_id).await?;
    tx.commit().await?;
    Ok(Json(user_json(&state, &customer, user).await?))
}

fn role_access(actor: &Actor) -> Result<(), ApiError> {
    if actor.is_admin() {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

async fn permission_catalog(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    role_access(&actor)?;
    let items: Vec<_> = PERMISSIONS
        .iter()
        .map(|(key, name, group, description)| {
            json!({
                "id":key,"name":name,"group":group,"description":description
            })
        })
        .collect();
    Ok(Json(json!({"items":items})))
}

#[derive(FromRow)]
struct Role {
    id: String,
    name: String,
    permissions: Vec<String>,
}

impl Role {
    fn value(&self) -> serde_json::Value {
        json!({"id":self.id, "name":self.name, "permissions":self.permissions})
    }
}

async fn roles(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
) -> ApiResult {
    role_access(&scope(&state, &headers, &customer).await?)?;
    let roles: Vec<Role> =
        sqlx::query_as("SELECT * FROM roles WHERE customer_id=$1 ORDER BY name,id")
            .bind(customer)
            .fetch_all(&state.pool)
            .await?;
    Ok(Json(
        json!({"items":roles.iter().map(Role::value).collect::<Vec<_>>()}),
    ))
}

async fn get_role(
    State(state): State<AppState>,
    Path((customer, role_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult {
    role_access(&scope(&state, &headers, &customer).await?)?;
    let role: Role = sqlx::query_as("SELECT * FROM roles WHERE customer_id=$1 AND id=$2")
        .bind(customer)
        .bind(role_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(role.value()))
}

#[derive(Deserialize)]
struct RoleInput {
    name: String,
    permissions: Vec<String>,
}

impl RoleInput {
    fn validate(&mut self) -> Result<(), ApiError> {
        self.name = required(&self.name, "角色名称", 80)?;
        if self
            .permissions
            .iter()
            .any(|key| !PERMISSIONS.iter().any(|entry| key == entry.0))
        {
            return Err(ApiError::bad("角色含未知权限"));
        }
        self.permissions.sort();
        self.permissions.dedup();
        Ok(())
    }
}

async fn create_role(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Json(mut input): Json<RoleInput>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    role_access(&actor)?;
    input.validate()?;
    let mut tx = state.pool.begin().await?;
    let role_id = id();
    let role: Role = sqlx::query_as(
        "INSERT INTO roles(customer_id,id,name,permissions) VALUES($1,$2,$3,$4) RETURNING *",
    )
    .bind(customer)
    .bind(&role_id)
    .bind(input.name)
    .bind(input.permissions)
    .fetch_one(&mut *tx)
    .await?;
    audit(&mut tx, &actor, "role.create", &role_id).await?;
    tx.commit().await?;
    Ok(Json(role.value()))
}

async fn edit_role(
    State(state): State<AppState>,
    Path((customer, role_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(mut input): Json<RoleInput>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    role_access(&actor)?;
    input.validate()?;
    let mut tx = state.pool.begin().await?;
    let role: Role = sqlx::query_as(
        "UPDATE roles SET name=$3,permissions=$4 WHERE customer_id=$1 AND id=$2 RETURNING *",
    )
    .bind(customer)
    .bind(&role_id)
    .bind(input.name)
    .bind(input.permissions)
    .fetch_one(&mut *tx)
    .await?;
    audit(&mut tx, &actor, "role.change", &role_id).await?;
    tx.commit().await?;
    Ok(Json(role.value()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssignRoles {
    role_ids: Vec<String>,
}

async fn assign_roles(
    State(state): State<AppState>,
    Path((customer, user_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(mut input): Json<AssignRoles>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    role_access(&actor)?;
    input.role_ids.sort();
    input.role_ids.dedup();
    let mut tx = state.pool.begin().await?;
    let user: User =
        sqlx::query_as("SELECT * FROM users WHERE customer_id=$1 AND id=$2 FOR UPDATE")
            .bind(&customer)
            .bind(&user_id)
            .fetch_one(&mut *tx)
            .await?;
    let known: Vec<String> =
        sqlx::query_scalar("SELECT id FROM roles WHERE customer_id=$1 AND id=ANY($2) ORDER BY id")
            .bind(&customer)
            .bind(&input.role_ids)
            .fetch_all(&mut *tx)
            .await?;
    if known != input.role_ids {
        return Err(ApiError::bad("角色不存在或不属于当前客户"));
    }
    sqlx::query("DELETE FROM user_roles WHERE customer_id=$1 AND user_id=$2")
        .bind(&customer)
        .bind(&user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO user_roles(customer_id,user_id,role_id) SELECT $1,$2,unnest($3::text[])",
    )
    .bind(&customer)
    .bind(&user_id)
    .bind(&input.role_ids)
    .execute(&mut *tx)
    .await?;
    audit(&mut tx, &actor, "roles.assign", &user_id).await?;
    tx.commit().await?;
    Ok(Json(user_json(&state, &customer, user).await?))
}
