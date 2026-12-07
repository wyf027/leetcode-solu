use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{NaiveDate, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use crate::{
    AppState,
    api::{ApiError, ApiResult},
    auth::{Actor, scope},
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_repeated_financial_inputs_without_rounding() {
        assert_eq!(money(&json!("268000.09")).unwrap(), 26_800_009);
        assert_eq!(money(&json!("52.5")).unwrap(), 5_250);
        assert!(money(&json!("10.999")).is_err());
        assert!(money(&json!("-1")).is_err());
        assert!(money(&json!("9999999999999999999999")).is_err());
        assert_eq!(money_text(16_002), "160.02");
    }
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/customers/{customer}/clients/{id}/followups",
            post(followup),
        )
        .route(
            "/customers/{customer}/projects/{id}/progress",
            post(progress),
        )
        .route(
            "/customers/{customer}/contracts/{id}/collection-check",
            post(collection_check),
        )
        .route(
            "/customers/{customer}/finance/payment-approvals",
            get(payment_list),
        )
        .route(
            "/customers/{customer}/finance/payment-approvals/{id}/confirmation",
            post(confirm_payment),
        )
        .route(
            "/customers/{customer}/finance/receipts",
            get(receipts).post(declare_receipt),
        )
        .route(
            "/customers/{customer}/finance/receipts/{id}/verify",
            post(verify_receipt),
        )
        .route("/customers/{customer}/finance/overview", get(overview))
        .route("/customers/{customer}/finance/invoices", get(invoices))
        .route("/customers/{customer}/seals", get(seals).post(create_seal))
        .route(
            "/customers/{customer}/seals/{id}",
            axum::routing::delete(delete_seal),
        )
        .route("/customers/{customer}/{kind}", get(list).post(create))
        .route(
            "/customers/{customer}/{kind}/{id}",
            get(detail).put(update).patch(update),
        )
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned()
}

fn required(value: &Value, key: &str, name: &str) -> Result<String, ApiError> {
    let answer = text(value, key);
    if answer.is_empty() || answer.chars().count() > 4000 {
        return Err(ApiError::bad(format!("请填写有效的{name}")));
    }
    Ok(answer)
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn money(value: &Value) -> Result<i64, ApiError> {
    let input = value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string());
    let (whole, fraction) = input.trim().split_once('.').unwrap_or((input.trim(), ""));
    if !digits(whole) || fraction.len() > 2 || (!fraction.is_empty() && !digits(fraction)) {
        return Err(ApiError::bad("金额须为非负数，最多保留两位小数"));
    }
    let total = whole
        .parse::<i64>()
        .ok()
        .and_then(|value| value.checked_mul(100));
    let cents = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().unwrap_or_default() * 10,
        _ => fraction.parse::<i64>().unwrap_or_default(),
    };
    total
        .and_then(|value| value.checked_add(cents))
        .ok_or_else(|| ApiError::bad("金额超出范围"))
}

fn positive_money(value: &Value) -> Result<i64, ApiError> {
    let amount = money(value)?;
    if amount == 0 {
        return Err(ApiError::bad("金额必须大于零"));
    }
    Ok(amount)
}

fn money_text(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn optional(value: &Value, key: &str) -> Option<String> {
    let input = text(value, key);
    (!input.is_empty()).then_some(input)
}

fn string_ids(value: &Value, key: &str) -> Result<Vec<String>, ApiError> {
    let Some(items) = value.get(key) else {
        return Ok(Vec::new());
    };
    let items = items
        .as_array()
        .ok_or_else(|| ApiError::bad("记录列表格式无效"))?;
    if items.len() > 50 {
        return Err(ApiError::bad("一次最多选择 50 条记录"));
    }
    let mut ids = Vec::new();
    for item in items {
        let id = item
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 128)
            .ok_or_else(|| ApiError::bad("记录标识格式无效"))?;
        if !ids.iter().any(|existing| existing == id) {
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
}

fn date(value: &Value, key: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(&text(value, key), "%Y-%m-%d")
        .map_err(|_| ApiError::bad("请填写有效日期"))
}

fn actual_date(value: &Value, key: &str) -> Result<NaiveDate, ApiError> {
    let day = date(value, key)?;
    if day > (Utc::now() + chrono::Duration::hours(8)).date_naive() {
        return Err(ApiError::bad("实际日期不能晚于今天"));
    }
    Ok(day)
}

fn actor_can_manage(actor: &Actor) -> bool {
    actor.role == "hq_admin" || actor.has("enterprise")
}

fn uses_business(actor: &Actor) -> Result<(), ApiError> {
    if actor_can_manage(actor) || actor.has("projects") {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

async fn choose_owner(
    tx: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: &str,
    requested: Option<String>,
) -> Result<String, ApiError> {
    let owner = requested.unwrap_or_else(|| actor.id.clone());
    if owner != actor.id && !actor_can_manage(actor) {
        return Err(ApiError::forbidden());
    }
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM users u WHERE u.customer_id=$1 AND u.id=$2 AND u.active
            AND (u.role='customer_admin' OR EXISTS(
              SELECT 1 FROM user_roles ar JOIN roles r ON r.customer_id=ar.customer_id AND r.id=ar.role_id
              WHERE ar.customer_id=u.customer_id AND ar.user_id=u.id AND 'projects'=ANY(r.permissions)
            )))",
    )
    .bind(customer)
    .bind(&owner)
    .fetch_one(&mut **tx)
    .await?;
    if !exists {
        return Err(ApiError::bad("请选择当前客户内可办理项目的在用成员"));
    }
    Ok(owner)
}

async fn open_project(
    tx: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: &str,
    project: &str,
) -> Result<(), ApiError> {
    let row = sqlx::query(
        "SELECT owner_id, closed FROM oa_projects WHERE customer_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(customer)
    .bind(project)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| ApiError::not_found())?;
    let owner: String = row.try_get("owner_id")?;
    if owner != actor.id && !actor_can_manage(actor) {
        return Err(ApiError::forbidden());
    }
    if row.try_get::<bool, _>("closed")? {
        return Err(ApiError::bad("该项目已关闭"));
    }
    Ok(())
}

const CLIENTS: &str = r#"
 SELECT jsonb_build_object('id',d.id,'name',c.name,'ownerId',d.owner_id,'ownerName',u.name,'basis',d.basis,'contact',d.contact,
   'latestFollowup',h.items->0, 'followups',h.items)
 FROM oa_clients d JOIN customers c ON c.id=d.id JOIN users u ON u.id=d.owner_id
 LEFT JOIN LATERAL (SELECT coalesce(jsonb_agg(jsonb_build_object('id',f.id,'result',f.result,'next',f.next_step,'nextDate',f.next_date,
   'projectId',f.project_id,'at',f.created_at,'by',r.name) ORDER BY f.created_at DESC), '[]') AS items
   FROM oa_followups f JOIN users r ON r.id=f.actor_id WHERE f.customer_id=d.customer_id AND f.client_id=d.id) h ON true
 WHERE d.customer_id=$1 AND ($2::text IS NULL OR d.id=$2)
 AND ($3 OR d.owner_id=$4 OR EXISTS (
   SELECT 1 FROM oa_project_clients pc JOIN oa_projects p ON p.customer_id=pc.customer_id AND p.id=pc.project_id
   WHERE pc.customer_id=d.customer_id AND pc.client_id=d.id AND p.owner_id=$4
 ))
 ORDER BY c.name
"#;

const PROJECTS: &str = r#"
 SELECT jsonb_build_object('id',p.id,'name',p.name,'ownerId',p.owner_id,'ownerName',u.name,'stage',p.stage,'summary',p.summary,
   'risk',p.risk,'closed',p.closed,'progress',p.progress,'createdAt',p.created_at,
   'clientIds',coalesce((SELECT jsonb_agg(pc.client_id ORDER BY pc.client_id) FROM oa_project_clients pc
      WHERE pc.customer_id=p.customer_id AND pc.project_id=p.id),'[]'))
 FROM oa_projects p JOIN users u ON u.id=p.owner_id
 WHERE p.customer_id=$1 AND ($2::text IS NULL OR p.id=$2) AND ($3 OR p.owner_id=$4)
 ORDER BY p.closed,p.created_at DESC,p.id
"#;

const CONTRACTS: &str = r#"
 SELECT jsonb_build_object('id',c.id,'number',c.number,'name',c.name,'ownerId',c.owner_id,'ownerName',u.name,
   'clientId',c.client_id,'clientName',d.name,'projectId',c.project_id,'projectName',p.name,'approvalId',c.approval_id,
   'amount',(c.amount::numeric/100)::numeric(20,2)::text,'firstAmount',(c.first_amount::numeric/100)::numeric(20,2)::text,
   'firstDate',c.first_date,'basis',c.basis,'approvalStatus',a.status,'risk',c.risk,'next',c.next_step,'history',log.items,
   'receiptStatus', CASE WHEN c.collection_check IS NULL THEN '待核实' ELSE '已人工核对' END,'collectionCheck',c.collection_check,
   'unpaid',c.collection_check->>'unpaid','createdAt',c.created_at)
 FROM oa_contracts c JOIN users u ON u.id=c.owner_id JOIN customers d ON d.id=c.client_id
 LEFT JOIN oa_projects p ON p.customer_id=c.customer_id AND p.id=c.project_id
 LEFT JOIN approvals a ON a.customer_id=c.customer_id AND a.id=c.approval_id
 LEFT JOIN LATERAL (
    SELECT coalesce(jsonb_agg(events.event ORDER BY events.when_at DESC NULLS LAST), '[]') AS items
    FROM (
      SELECT history.item AS event, (history.item->>'at')::timestamptz AS when_at FROM jsonb_array_elements(c.history) history(item)
      UNION ALL
      SELECT jsonb_build_object('at', h.created_at, 'by', h.actor_name, 'comment', h.comment,
        'action', CASE h.action WHEN 'submit' THEN '发起审批' WHEN 'approve' THEN '同意审批'
                    WHEN 'reject' THEN '驳回审批' END), h.created_at
      FROM approval_history h WHERE h.approval_id=a.id AND
        ($3 OR a.applicant_id=$4 OR EXISTS(SELECT 1 FROM approval_steps st WHERE st.approval_id=a.id AND st.approver_id=$4)
          OR EXISTS(SELECT 1 FROM approval_cc ac WHERE ac.approval_id=a.id AND ac.user_id=$4))
    ) events
 ) log ON true
 WHERE c.customer_id=$1 AND ($2::text IS NULL OR c.id=$2) AND ($3 OR c.owner_id=$4 OR p.owner_id=$4)
 ORDER BY c.created_at DESC,c.id
"#;

async fn records(
    pool: &PgPool,
    actor: &Actor,
    customer: &str,
    kind: &str,
    id: Option<&str>,
) -> Result<Vec<Value>, ApiError> {
    let query = match kind {
        "clients" => CLIENTS,
        "projects" => PROJECTS,
        "contracts" => CONTRACTS,
        "schedules" | "contacts" | "knowledge" | "reports" => {
            return utility_items(pool, actor, customer, kind, id).await;
        }
        _ => return Err(ApiError::not_found()),
    };
    uses_business(actor)?;
    Ok(sqlx::query_scalar(query)
        .bind(customer)
        .bind(id)
        .bind(actor_can_manage(actor))
        .bind(&actor.id)
        .fetch_all(pool)
        .await?)
}

async fn utility_items(
    pool: &PgPool,
    actor: &Actor,
    customer: &str,
    kind: &str,
    id: Option<&str>,
) -> Result<Vec<Value>, ApiError> {
    let (read, write) = match kind {
        "schedules" | "contacts" | "invoices" => (false, false),
        "knowledge" => (actor.has("knowledge_read"), actor.has("knowledge_write")),
        "reports" => (
            actor.has("disclosure_read") || actor.has("audit_read"),
            actor.has("disclosure_write"),
        ),
        _ => (false, false),
    };
    let items = sqlx::query_scalar(r#"
        SELECT data || jsonb_build_object('id',id,'createdAt',created_at)
        FROM oa_utilities WHERE (customer_id=$1 OR (kind='contacts' AND owner_id=$4))
          AND kind=$2 AND ($3::text IS NULL OR id=$3)
          AND ((owner_id=$4 AND (kind IN ('schedules','contacts') OR $6))
            OR (kind='knowledge' AND $5 AND data->>'status'='published')
            OR (kind='reports' AND $5 AND data->>'recipientId'=$4 AND data->>'status' IN ('published','sent'))
            OR (kind='invoices' AND $7))
        ORDER BY created_at DESC
    "#).bind(customer).bind(kind).bind(id).bind(&actor.id).bind(read).bind(write).bind(actor_can_manage(actor))
        .fetch_all(pool).await?;
    Ok(items)
}

async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, kind)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let mut items = records(&state.pool, &actor, &customer, &kind, None).await?;
    if let Some(project) = query.get("projectId").filter(|s| !s.is_empty()) {
        items.retain(|item| item.get("projectId").and_then(Value::as_str) == Some(project));
    }
    if let Some(search) = query
        .get("search")
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
    {
        items.retain(|item| {
            ["name", "title", "number", "clientName"]
                .iter()
                .any(|key| text(item, key).to_lowercase().contains(&search))
        });
    }
    match query.get("filter").map(String::as_str) {
        Some("approval") => {
            items.retain(|item| item.get("approvalStatus") == Some(&json!("pending")))
        }
        Some("receipts") => {
            items.retain(|item| item.get("receiptStatus") == Some(&json!("待核实")))
        }
        _ => {}
    }
    let total = items.len();
    if let Some(size) = query
        .get("pageSize")
        .and_then(|value| value.parse::<usize>().ok())
    {
        let size = size.clamp(1, 100);
        let page = query
            .get("page")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(1)
            .max(1);
        items = items
            .into_iter()
            .skip(page.saturating_sub(1).saturating_mul(size))
            .take(size)
            .collect();
    }
    Ok(Json(json!({"items":items,"total":total})))
}

async fn one(
    pool: &PgPool,
    actor: &Actor,
    customer: &str,
    kind: &str,
    id: &str,
) -> Result<Value, ApiError> {
    records(pool, actor, customer, kind, Some(id))
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::not_found())
}

async fn detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, kind, id)): Path<(String, String, String)>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    Ok(Json(one(&state.pool, &actor, &customer, &kind, &id).await?))
}

fn activity(actor: &Actor, action: &str) -> Value {
    json!({"at":Utc::now(),"by":actor.name,"action":action})
}

async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, kind)): Path<(String, String)>,
    Json(input): Json<Value>,
) -> ApiResult {
    save(&state, &headers, &customer, &kind, None, input).await
}

async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, kind, id)): Path<(String, String, String)>,
    Json(input): Json<Value>,
) -> ApiResult {
    save(&state, &headers, &customer, &kind, Some(id), input).await
}

async fn save(
    state: &AppState,
    headers: &HeaderMap,
    customer: &str,
    kind: &str,
    existing: Option<String>,
    input: Value,
) -> ApiResult {
    let actor = scope(state, headers, customer).await?;
    let input = input
        .as_object()
        .ok_or_else(|| ApiError::bad("请提交有效记录"))?;
    let mut values = match existing.as_deref() {
        Some(id) => one(&state.pool, &actor, customer, kind, id).await?,
        None => json!({}),
    };
    for (key, value) in input {
        values[key] = value.clone();
    }
    let is_new = existing.is_none();
    let id = existing.unwrap_or_else(|| Uuid::new_v4().to_string());
    let mut tx = state.pool.begin().await?;
    match kind {
        "clients" => {
            uses_business(&actor)?;
            let name = required(&values, "name", "客户名称")?;
            let owner =
                choose_owner(&mut tx, &actor, customer, optional(&values, "ownerId")).await?;
            if is_new {
                sqlx::query("INSERT INTO customers (id,name) VALUES ($1,$2)")
                    .bind(&id)
                    .bind(name)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("INSERT INTO oa_clients(customer_id,id,owner_id,basis,contact) VALUES ($1,$2,$3,$4,$5)")
                    .bind(customer).bind(&id).bind(owner).bind(text(&values,"basis")).bind(text(&values,"contact")).execute(&mut *tx).await?;
            } else {
                let previous_owner = sqlx::query_scalar::<_, String>(
                    "SELECT owner_id FROM oa_clients WHERE customer_id=$1 AND id=$2 FOR UPDATE",
                )
                .bind(customer)
                .bind(&id)
                .fetch_one(&mut *tx)
                .await?;
                if previous_owner != actor.id && !actor_can_manage(&actor) {
                    return Err(ApiError::forbidden());
                }
                sqlx::query("UPDATE customers SET name=$2 WHERE id=$1")
                    .bind(&id)
                    .bind(name)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE oa_clients SET owner_id=$3,basis=$4,contact=$5 WHERE customer_id=$1 AND id=$2")
                    .bind(customer).bind(&id).bind(owner).bind(text(&values,"basis")).bind(text(&values,"contact")).execute(&mut *tx).await?;
            }
        }
        "projects" => {
            uses_business(&actor)?;
            let name = required(&values, "name", "项目名称")?;
            let owner =
                choose_owner(&mut tx, &actor, customer, optional(&values, "ownerId")).await?;
            let stage = optional(&values, "stage")
                .filter(|s| s != "已关闭")
                .unwrap_or_else(|| "进行中".to_owned());
            let summary = optional(&values, "summary")
                .or_else(|| optional(&values, "description"))
                .unwrap_or_default();
            let risk = text(&values, "risk");
            let clients = string_ids(&values, "clientIds")?;
            if is_new {
                sqlx::query("INSERT INTO oa_projects(customer_id,id,owner_id,name,stage,summary,risk) VALUES($1,$2,$3,$4,$5,$6,$7)")
                    .bind(customer).bind(&id).bind(owner).bind(name).bind(stage).bind(summary).bind(risk).execute(&mut *tx).await?;
            } else {
                open_project(&mut tx, &actor, customer, &id).await?;
                sqlx::query("UPDATE oa_projects SET owner_id=$3,name=$4,stage=$5,summary=$6,risk=$7 WHERE customer_id=$1 AND id=$2")
                    .bind(customer).bind(&id).bind(owner).bind(name).bind(stage).bind(summary).bind(risk).execute(&mut *tx).await?;
                let used = sqlx::query_scalar::<_,bool>(r#"
                    SELECT EXISTS(SELECT 1 FROM oa_contracts WHERE customer_id=$1 AND project_id=$2 AND NOT(client_id=ANY($3)))
                        OR EXISTS(SELECT 1 FROM oa_followups WHERE customer_id=$1 AND project_id=$2 AND NOT(client_id=ANY($3)))
                "#).bind(customer).bind(&id).bind(&clients).fetch_one(&mut *tx).await?;
                if used {
                    return Err(ApiError::bad("有业务记录的客户关联需要保留"));
                }
                sqlx::query("DELETE FROM oa_project_clients WHERE customer_id=$1 AND project_id=$2 AND NOT (client_id=ANY($3))")
                    .bind(customer).bind(&id).bind(&clients).execute(&mut *tx).await?;
            }
            for client in clients {
                let exists = sqlx::query_scalar::<_,bool>(r#"
                    SELECT EXISTS(SELECT 1 FROM oa_clients d WHERE d.customer_id=$1 AND d.id=$2 AND
                       ($3 OR d.owner_id=$4 OR EXISTS(SELECT 1 FROM oa_project_clients WHERE customer_id=$1 AND project_id=$5 AND client_id=$2)))
                "#).bind(customer).bind(&client).bind(actor_can_manage(&actor)).bind(&actor.id).bind(&id).fetch_one(&mut *tx).await?;
                if !exists {
                    return Err(ApiError::bad("选择的客户不在可用范围内"));
                }
                sqlx::query("INSERT INTO oa_project_clients(customer_id,project_id,client_id) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
                    .bind(customer).bind(&id).bind(client).execute(&mut *tx).await?;
            }
        }
        "contracts" => {
            uses_business(&actor)?;
            save_contract(&mut tx, &actor, customer, &id, is_new, &values).await?;
        }
        "schedules" | "contacts" | "knowledge" | "reports" => {
            save_utility(&mut tx, &actor, customer, kind, &id, is_new, values).await?;
        }
        _ => return Err(ApiError::not_found()),
    }
    tx.commit().await?;
    // Returning the saved record also covers a manager reassigning the record.
    Ok(Json(one(&state.pool, &actor, customer, kind, &id).await?))
}

async fn save_contract(
    tx: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: &str,
    id: &str,
    is_new: bool,
    values: &Value,
) -> Result<(), ApiError> {
    let name = required(values, "name", "合同名称")?;
    let number = optional(values, "number")
        .unwrap_or_else(|| format!("HT-{}-{}", Utc::now().format("%Y%m%d"), &id[..8]));
    if !is_new {
        let owner = sqlx::query_scalar::<_, String>(
            "SELECT owner_id FROM oa_contracts WHERE customer_id=$1 AND id=$2 FOR UPDATE",
        )
        .bind(customer)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
        if owner != actor.id && !actor_can_manage(actor) {
            return Err(ApiError::forbidden());
        }
    }
    let owner = choose_owner(tx, actor, customer, optional(values, "ownerId")).await?;
    let client = required(values, "clientId", "客户")?;
    let project = optional(values, "projectId");
    let approval = optional(values, "approvalId");
    let amount = positive_money(&values["amount"])?;
    let first = match values
        .get("firstAmount")
        .filter(|v| !v.is_null() && v.as_str() != Some(""))
    {
        Some(value) => Some(money(value)?),
        None => None,
    };
    if first.is_some_and(|first| first > amount) {
        return Err(ApiError::bad("首期计划金额不能高于合同金额"));
    }
    let first_date = optional(values, "firstDate")
        .map(|_| date(values, "firstDate"))
        .transpose()?;
    let basis = required(values, "basis", "建档依据")?;
    if let Some(project) = &project {
        open_project(tx, actor, customer, project).await?;
        let available = sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM oa_project_clients WHERE customer_id=$1 AND project_id=$2 AND client_id=$3)")
            .bind(customer).bind(project).bind(&client).fetch_one(&mut **tx).await?;
        if !available {
            return Err(ApiError::bad("请先将该客户关联到当前项目"));
        }
    } else {
        let available = sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM oa_clients WHERE customer_id=$1 AND id=$2 AND (owner_id=$3 OR $4))")
            .bind(customer).bind(&client).bind(&actor.id).bind(actor_can_manage(actor)).fetch_one(&mut **tx).await?;
        if !available {
            return Err(ApiError::bad("请选择当前范围内的客户"));
        }
    }
    if let Some(approval) = &approval {
        let project = project
            .as_ref()
            .ok_or_else(|| ApiError::bad("关联审批前请选择项目"))?;
        let approved = sqlx::query_scalar::<_,bool>(r#"
            SELECT EXISTS(SELECT 1 FROM approvals a WHERE a.customer_id=$1 AND a.project_id=$2 AND a.id=$3 AND a.flow_key='contract'
              AND ($4 OR a.applicant_id=$5
                OR EXISTS(SELECT 1 FROM approval_steps st WHERE st.approval_id=a.id AND st.approver_id=$5)
                OR EXISTS(SELECT 1 FROM approval_cc ac WHERE ac.approval_id=a.id AND ac.user_id=$5)))
        "#).bind(customer).bind(project).bind(approval).bind(actor_can_manage(actor)).bind(&actor.id).fetch_one(&mut **tx).await?;
        if !approved {
            return Err(ApiError::bad("只能关联当前项目下可见的合同审批单"));
        }
    }
    let history = json!([activity(
        actor,
        if is_new {
            "登记合同"
        } else {
            "更新合同资料"
        }
    )]);
    sqlx::query(r#"
        INSERT INTO oa_contracts (customer_id,id,number,name,owner_id,client_id,project_id,approval_id,amount,first_amount,first_date,basis,next_step,risk,history)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
        ON CONFLICT (customer_id,id) DO UPDATE SET number=$3,name=$4,owner_id=$5,client_id=$6,project_id=$7,approval_id=$8,
          amount=$9,first_amount=$10,first_date=$11,basis=$12,next_step=$13,risk=$14,history=oa_contracts.history || $15,
          collection_check=CASE WHEN oa_contracts.first_amount IS DISTINCT FROM $10 OR oa_contracts.first_date IS DISTINCT FROM $11
             THEN NULL ELSE oa_contracts.collection_check END
    "#).bind(customer).bind(id).bind(number).bind(name).bind(owner).bind(client).bind(project).bind(approval).bind(amount)
        .bind(first).bind(first_date).bind(basis).bind(text(values,"next")).bind(text(values,"risk")).bind(history)
        .execute(&mut **tx).await.map_err(|error| match error.as_database_error().and_then(|e| e.constraint()) {
            Some("oa_contracts_customer_id_number_key") => ApiError::bad("合同编号已存在"),
            Some("oa_contracts_customer_id_approval_id_key") => ApiError::bad("此审批已关联合同"),
            _ => error.into(),
        })?;
    Ok(())
}

async fn save_utility(
    tx: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: &str,
    kind: &str,
    id: &str,
    is_new: bool,
    values: Value,
) -> Result<(), ApiError> {
    let record = match kind {
        "schedules" => {
            let date = date(&values, "date")?;
            let time = text(&values, "time");
            chrono::NaiveTime::parse_from_str(&time, "%H:%M")
                .map_err(|_| ApiError::bad("请填写有效时间"))?;
            let timezone = optional(&values, "timezone").unwrap_or_else(|| "Asia/Shanghai".into());
            if timezone.parse::<chrono_tz::Tz>().is_err() {
                return Err(ApiError::bad("请选择有效时区"));
            }
            let project = optional(&values, "projectId");
            if let Some(project) = &project {
                open_project(tx, actor, customer, project).await?;
            }
            json!({"title":required(&values,"title","事项")?,"date":date,"time":time,"timezone":timezone,"note":text(&values,"note"),"projectId":project})
        }
        "contacts" => {
            json!({"name":required(&values,"name","联系人")?,"phone":text(&values,"phone"),"note":text(&values,"note")})
        }
        "knowledge" => {
            if !actor.has("knowledge_write") {
                return Err(ApiError::forbidden());
            }
            let status = if is_new {
                "draft"
            } else {
                values["status"]
                    .as_str()
                    .filter(|s| *s == "draft" || *s == "published")
                    .unwrap_or("draft")
            };
            json!({"title":required(&values,"title","标题")?,"body":required(&values,"body","内容")?,"status":status})
        }
        "reports" => {
            if !actor.has("disclosure_write") {
                return Err(ApiError::forbidden());
            }
            let recipient = optional(&values, "recipientId");
            if let Some(recipient) = &recipient {
                let valid = sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM users WHERE customer_id=$1 AND id=$2 AND active)",
                )
                .bind(customer)
                .bind(recipient)
                .fetch_one(&mut **tx)
                .await?;
                if !valid {
                    return Err(ApiError::bad("收件人须为当前客户成员"));
                }
            }
            json!({"title":required(&values,"title","标题")?,"body":required(&values,"body","内容")?,"recipientId":recipient,"status":"draft"})
        }
        _ => return Err(ApiError::not_found()),
    };
    if is_new {
        sqlx::query(
            "INSERT INTO oa_utilities(customer_id,id,kind,owner_id,data) VALUES($1,$2,$3,$4,$5)",
        )
        .bind(customer)
        .bind(id)
        .bind(kind)
        .bind(&actor.id)
        .bind(record)
        .execute(&mut **tx)
        .await?;
    } else {
        let updated = sqlx::query("UPDATE oa_utilities SET data=$5 WHERE (customer_id=$1 OR kind='contacts') AND id=$2 AND kind=$3 AND owner_id=$4")
            .bind(customer).bind(id).bind(kind).bind(&actor.id).bind(record).execute(&mut **tx).await?;
        if updated.rows_affected() != 1 {
            return Err(ApiError::forbidden());
        }
    }
    Ok(())
}

async fn followup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, id)): Path<(String, String)>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let client = one(&state.pool, &actor, &customer, "clients", &id).await?;
    let mut tx = state.pool.begin().await?;
    let project = optional(&values, "projectId");
    if let Some(project) = &project {
        open_project(&mut tx, &actor, &customer, project).await?;
    }
    if project.is_none()
        && client["ownerId"].as_str() != Some(&actor.id)
        && !actor_can_manage(&actor)
    {
        return Err(ApiError::forbidden());
    }
    let next_date = optional(&values, "nextDate")
        .map(|_| date(&values, "nextDate"))
        .transpose()?;
    sqlx::query("INSERT INTO oa_followups(customer_id,client_id,id,project_id,actor_id,result,next_step,next_date) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(&customer).bind(&id).bind(Uuid::new_v4().to_string()).bind(project).bind(&actor.id)
        .bind(required(&values,"result","沟通结果")?).bind(required(&values,"next","下一步")?).bind(next_date).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        one(&state.pool, &actor, &customer, "clients", &id).await?,
    ))
}

async fn progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, id)): Path<(String, String)>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    uses_business(&actor)?;
    let stage = required(&values, "stage", "项目阶段")?;
    let closed = stage == "已关闭" || values["closed"].as_bool().unwrap_or(false);
    let stage = if closed {
        "已关闭".to_owned()
    } else {
        stage
    };
    let summary = optional(&values, "summary")
        .or_else(|| optional(&values, "result"))
        .unwrap_or_default();
    let risk = text(&values, "risk");
    let history =
        json!([{"at":Utc::now(),"by":actor.name,"stage":stage,"summary":summary,"risk":risk}]);
    let mut tx = state.pool.begin().await?;
    open_project(&mut tx, &actor, &customer, &id).await?;
    sqlx::query("UPDATE oa_projects SET stage=$3,summary=$4,risk=$5,closed=$6,progress=$7 || progress WHERE customer_id=$1 AND id=$2")
        .bind(&customer).bind(&id).bind(stage).bind(summary).bind(risk).bind(closed).bind(history).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        one(&state.pool, &actor, &customer, "projects", &id).await?,
    ))
}

async fn finance_contract(
    tx: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: &str,
    id: &str,
) -> Result<Option<i64>, ApiError> {
    uses_business(actor)?;
    let row = sqlx::query(
        r#"
        SELECT c.first_amount,c.owner_id,p.owner_id AS project_owner FROM oa_contracts c
        LEFT JOIN oa_projects p ON p.customer_id=c.customer_id AND p.id=c.project_id
        WHERE c.customer_id=$1 AND c.id=$2 FOR UPDATE OF c
    "#,
    )
    .bind(customer)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let owner: String = row.try_get("owner_id")?;
    let project_owner: Option<String> = row.try_get("project_owner")?;
    if !actor_can_manage(actor) && owner != actor.id && project_owner.as_deref() != Some(&actor.id)
    {
        return Err(ApiError::forbidden());
    }
    Ok(row.try_get("first_amount")?)
}

async fn receipt_items(
    pool: &PgPool,
    actor: &Actor,
    customer: &str,
    receipt: Option<&str>,
) -> Result<Vec<Value>, ApiError> {
    uses_business(actor)?;
    Ok(sqlx::query_scalar(r#"
        SELECT jsonb_build_object('id',r.id,'contractId',r.contract_id,'contractName',c.name,'date',r.paid_date,
            'amount',(r.amount::numeric/100)::numeric(20,2)::text,'evidence',r.evidence,'createdAt',r.created_at,
            'status',CASE WHEN r.verified_at IS NULL THEN 'pending' ELSE 'verified' END,
            'verifiedAt',r.verified_at,'verifiedBy',reviewer.name,'verificationEvidence',r.verification_evidence)
        FROM oa_receipts r JOIN oa_contracts c ON c.customer_id=r.customer_id AND c.id=r.contract_id
        LEFT JOIN oa_projects p ON p.customer_id=c.customer_id AND p.id=c.project_id
        LEFT JOIN users reviewer ON reviewer.id=r.verified_by
        WHERE r.customer_id=$1 AND ($2::text IS NULL OR r.id=$2) AND ($3 OR c.owner_id=$4 OR p.owner_id=$4)
        ORDER BY r.created_at DESC
    "#).bind(customer).bind(receipt).bind(actor_can_manage(actor)).bind(&actor.id).fetch_all(pool).await?)
}

async fn receipts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    Ok(Json(
        json!({"items":receipt_items(&state.pool,&actor,&customer,None).await?}),
    ))
}

async fn declare_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let contract = required(&values, "contractId", "合同")?;
    let amount = positive_money(&values["amount"])?;
    let paid = actual_date(&values, "date")?;
    let evidence = required(&values, "evidence", "回款依据")?;
    let id = Uuid::new_v4().to_string();
    let mut tx = state.pool.begin().await?;
    finance_contract(&mut tx, &actor, &customer, &contract).await?;
    sqlx::query("INSERT INTO oa_receipts(customer_id,id,contract_id,actor_id,amount,paid_date,evidence) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(&customer).bind(&id).bind(&contract).bind(&actor.id).bind(amount).bind(paid).bind(evidence).execute(&mut *tx).await?;
    sqlx::query("UPDATE oa_contracts SET collection_check=NULL,history=history || $3 WHERE customer_id=$1 AND id=$2")
        .bind(&customer).bind(&contract).bind(json!([activity(&actor,"申报回款，待核实")])).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        receipt_items(&state.pool, &actor, &customer, Some(&id))
            .await?
            .remove(0),
    ))
}

async fn verify_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, id)): Path<(String, String)>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    if !actor_can_manage(&actor) {
        return Err(ApiError::forbidden());
    }
    let evidence = required(&values, "evidence", "核实依据")?;
    let mut tx = state.pool.begin().await?;
    let contract = sqlx::query_scalar::<_, String>(
        "SELECT contract_id FROM oa_receipts WHERE customer_id=$1 AND id=$2",
    )
    .bind(&customer)
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    finance_contract(&mut tx, &actor, &customer, &contract).await?;
    let changed=sqlx::query("UPDATE oa_receipts SET verified_by=$3,verified_at=now(),verification_evidence=$4 WHERE customer_id=$1 AND id=$2 AND verified_at IS NULL")
        .bind(&customer).bind(&id).bind(&actor.id).bind(evidence).execute(&mut *tx).await?.rows_affected();
    if changed > 0 {
        sqlx::query("UPDATE oa_contracts SET collection_check=NULL,history=history || $3 WHERE customer_id=$1 AND id=$2")
            .bind(&customer).bind(&contract).bind(json!([activity(&actor,"核实回款凭据")])).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(
        receipt_items(&state.pool, &actor, &customer, Some(&id))
            .await?
            .remove(0),
    ))
}

async fn collection_check(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, id)): Path<(String, String)>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    if !actor_can_manage(&actor) {
        return Err(ApiError::forbidden());
    }
    let evidence = required(&values, "evidence", "核对依据")?;
    let through = actual_date(&values, "date")?;
    let mut tx = state.pool.begin().await?;
    let plan = finance_contract(&mut tx, &actor, &customer, &id)
        .await?
        .ok_or_else(|| ApiError::bad("该合同尚未填写首期计划金额"))?;
    let (pending,total)=sqlx::query_as::<_,(i64,i64)>(r#"
        SELECT count(*) FILTER(WHERE verified_at IS NULL), coalesce(sum(amount) FILTER(WHERE verified_at IS NOT NULL),0)::bigint
        FROM oa_receipts WHERE customer_id=$1 AND contract_id=$2 AND paid_date <= $3
    "#).bind(&customer).bind(&id).bind(through).fetch_one(&mut *tx).await?;
    if pending > 0 {
        return Err(ApiError::bad("请先核实截至该日期的回款凭据"));
    }
    if total > plan {
        return Err(ApiError::bad("已核实回款超过首期计划，请核对回款归属"));
    }
    let record = json!({"date":through,"by":actor.name,"at":Utc::now(),"evidence":evidence,
        "received":money_text(total),"unpaid":money_text(plan-total)});
    sqlx::query("UPDATE oa_contracts SET collection_check=$3,history=history || $4 WHERE customer_id=$1 AND id=$2")
        .bind(&customer).bind(&id).bind(record).bind(json!([activity(&actor,"核对首期回款记录")])).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        one(&state.pool, &actor, &customer, "contracts", &id).await?,
    ))
}

const PAYMENTS: &str = r#"
    SELECT a.id,a.number,a.title,a.values_json,
      CASE WHEN p.approval_id IS NOT NULL THEN jsonb_build_object('id',p.approval_id,'amount',
        (p.amount::numeric/100)::numeric(20,2)::text,'paidDate',p.paid_date,'reference',p.reference,
        'receiptIds',p.receipt_ids,'confirmedBy',u.name,'confirmedAt',p.created_at) END AS confirmation
    FROM approvals a
    LEFT JOIN oa_payment_confirmations p ON p.customer_id=a.customer_id AND p.approval_id=a.id
    LEFT JOIN users u ON u.id=p.actor_id
    WHERE a.customer_id=$1 AND a.status='approved' AND a.flow_key='payment' AND ($2::text IS NULL OR a.id=$2)
        AND ($3 OR a.applicant_id=$4 OR EXISTS(SELECT 1 FROM approval_steps s WHERE s.approval_id=a.id AND s.approver_id=$4))
    ORDER BY a.created_at DESC
"#;

async fn approval_payments(
    pool: &PgPool,
    actor: &Actor,
    customer: &str,
    id: Option<&str>,
) -> Result<Vec<Value>, ApiError> {
    uses_business(actor)?;
    let rows = sqlx::query(PAYMENTS)
        .bind(customer)
        .bind(id)
        .bind(actor_can_manage(actor))
        .bind(&actor.id)
        .fetch_all(pool)
        .await?;
    let mut items = Vec::new();
    for row in rows {
        let values: Value = row.try_get("values_json")?;
        let confirmation: Option<Value> = row.try_get("confirmation")?;
        let amount = money(&values["amount"])
            .ok()
            .filter(|cents| *cents > 0)
            .map(money_text);
        let payee = text(&values, "payee");
        items.push(json!({"id":row.try_get::<String,_>("id")?,"number":row.try_get::<String,_>("number")?,
            "title":row.try_get::<String,_>("title")?,"payee":payee,"amount":amount,
            "status": if confirmation.is_some() {"confirmed"} else {"pending"},
            "canConfirm":confirmation.is_none()&&actor_can_manage(actor)&&amount.is_some()&&!payee.is_empty(),
            "confirmation":confirmation}));
    }
    Ok(items)
}

async fn payment_list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    Ok(Json(
        json!({"items":approval_payments(&state.pool,&actor,&customer,None).await?}),
    ))
}

async fn files_owned(
    tx: &mut Transaction<'_, Postgres>,
    actor: &Actor,
    customer: &str,
    ids: &[String],
    seal: bool,
) -> Result<(), ApiError> {
    let mut ordered = ids.to_vec();
    ordered.sort();
    for id in ordered {
        let row=sqlx::query("SELECT content_type,size FROM attachments WHERE id=$1 AND customer_id=$2 AND owner_id=$3 FOR UPDATE")
            .bind(&id).bind(customer).bind(&actor.id).fetch_optional(&mut **tx).await?.ok_or_else(||ApiError::bad("附件无效或不在当前账号范围"))?;
        let queued = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM oa_file_cleanup WHERE file_id=$1)",
        )
        .bind(&id)
        .fetch_one(&mut **tx)
        .await?;
        if queued {
            return Err(ApiError::bad("附件已删除，请重新上传"));
        }
        if seal {
            let mime: String = row.try_get("content_type")?;
            let size: i64 = row.try_get("size")?;
            if !matches!(mime.as_str(), "image/jpeg" | "image/png") || size > 10 * 1024 * 1024 {
                return Err(ApiError::bad("签章材料须为 JPG 或 PNG，每张最大 10 MB"));
            }
        }
    }
    Ok(())
}

async fn confirm_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, id)): Path<(String, String)>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    if !actor_can_manage(&actor) {
        return Err(ApiError::forbidden());
    }
    let mut tx = state.pool.begin().await?;
    let src=sqlx::query_scalar::<_,Value>("SELECT values_json FROM approvals WHERE customer_id=$1 AND id=$2 AND flow_key='payment' AND status='approved' FOR UPDATE")
        .bind(&customer).bind(&id).fetch_optional(&mut *tx).await?.ok_or_else(||ApiError::bad("请选择已通过的付款审批单"))?;
    let exists=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM oa_payment_confirmations WHERE customer_id=$1 AND approval_id=$2)")
        .bind(&customer).bind(&id).fetch_one(&mut *tx).await?;
    if !exists {
        let paid_date = actual_date(&values, "paidDate")?;
        let amount = positive_money(&values["amount"])?;
        let reference = text(&values, "reference");
        let receipt_ids = string_ids(&values, "receiptIds")?;
        if reference.is_empty() && receipt_ids.is_empty() {
            return Err(ApiError::bad("请填写流水号或上传付款回单"));
        }
        if text(&src, "payee").is_empty() || amount != positive_money(&src["amount"])? {
            return Err(ApiError::bad(
                "实付总额须等于审批金额，且审批单须标明收款方",
            ));
        }
        files_owned(&mut tx, &actor, &customer, &receipt_ids, false).await?;
        sqlx::query("INSERT INTO oa_payment_confirmations(customer_id,approval_id,amount,paid_date,reference,receipt_ids,actor_id) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(&customer).bind(&id).bind(amount).bind(paid_date).bind(reference).bind(receipt_ids).bind(&actor.id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(
        approval_payments(&state.pool, &actor, &customer, Some(&id))
            .await?
            .remove(0),
    ))
}

async fn overview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let contracts = records(&state.pool, &actor, &customer, "contracts", None).await?;
    let payments = approval_payments(&state.pool, &actor, &customer, None).await?;
    let receipts = receipt_items(&state.pool, &actor, &customer, None).await?;
    let pending = payments
        .iter()
        .filter(|row| row["status"] == "pending")
        .count();
    let wait = receipts
        .iter()
        .filter(|row| row["status"] == "pending")
        .count();
    Ok(Json(
        json!({"contractCount":contracts.len(),"paymentPending":pending,"receiptPending":wait,"balance":null}),
    ))
}

async fn invoices(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    uses_business(&actor)?;
    Ok(Json(
        json!({"items":utility_items(&state.pool,&actor,&customer,"invoices",None).await?}),
    ))
}

async fn enterprise_items(
    pool: &PgPool,
    customer: &str,
    actor: &str,
    id: Option<&str>,
) -> Result<Vec<Value>, ApiError> {
    Ok(sqlx::query_scalar(r#"
        SELECT jsonb_build_object('id',id,'name',name,'creditCode',credit_code,'licenseId',license_id,'imageId',image_id,'createdAt',created_at)
        FROM oa_seals WHERE customer_id=$1 AND owner_id=$2 AND ($3::text IS NULL OR id=$3) ORDER BY created_at DESC
    "#).bind(customer).bind(actor).bind(id).fetch_all(pool).await?)
}

async fn seals(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let seal = sqlx::query_scalar::<_, String>("SELECT seal_text FROM users WHERE id=$1")
        .bind(&actor.id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(
        json!({"personal":{"text":seal},"items":enterprise_items(&state.pool,&customer,&actor.id,None).await?}),
    ))
}

async fn create_seal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(customer): Path<String>,
    Json(values): Json<Value>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let name = required(&values, "name", "企业名称")?;
    let code = required(&values, "creditCode", "统一社会信用代码")?;
    let license = required(&values, "licenseId", "营业执照")?;
    let image = required(&values, "imageId", "签章图片")?;
    if image == license {
        return Err(ApiError::bad("请分别上传营业执照和签章图片"));
    }
    let id = Uuid::new_v4().to_string();
    let mut tx = state.pool.begin().await?;
    files_owned(
        &mut tx,
        &actor,
        &customer,
        &[license.clone(), image.clone()],
        true,
    )
    .await?;
    sqlx::query("INSERT INTO oa_seals(customer_id,id,owner_id,name,credit_code,license_id,image_id) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(&customer).bind(&id).bind(&actor.id).bind(name).bind(code).bind(license).bind(image).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        enterprise_items(&state.pool, &customer, &actor.id, Some(&id))
            .await?
            .into_iter()
            .next()
            .ok_or_else(ApiError::not_found)?,
    ))
}

async fn delete_seal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((customer, id)): Path<(String, String)>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let mut tx = state.pool.begin().await?;
    let record=sqlx::query_as::<_,(String,String)>("DELETE FROM oa_seals WHERE customer_id=$1 AND id=$2 AND owner_id=$3 RETURNING license_id,image_id")
        .bind(&customer).bind(id).bind(&actor.id).fetch_optional(&mut *tx).await?.ok_or_else(ApiError::not_found)?;
    let mut files = [record.0, record.1];
    files.sort();
    for file in files {
        sqlx::query_scalar::<_, String>("SELECT id FROM attachments WHERE id=$1 FOR UPDATE")
            .bind(&file)
            .fetch_optional(&mut *tx)
            .await?;
        let removed = sqlx::query(
            r#"
            DELETE FROM attachments WHERE id=$1 AND customer_id=$2 AND owner_id=$3
            AND NOT EXISTS(SELECT 1 FROM oa_seals WHERE license_id=$1 OR image_id=$1)
            AND NOT EXISTS(SELECT 1 FROM approval_attachments WHERE attachment_id=$1)
            AND NOT EXISTS(SELECT 1 FROM oa_payment_confirmations WHERE $1=ANY(receipt_ids))
        "#,
        )
        .bind(&file)
        .bind(&customer)
        .bind(&actor.id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if removed > 0 {
            sqlx::query("INSERT INTO oa_file_cleanup(file_id) VALUES($1) ON CONFLICT DO NOTHING")
                .bind(file)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}

pub(crate) async fn can_download(
    pool: &PgPool,
    actor: &Actor,
    file_id: &str,
) -> Result<bool, ApiError> {
    let allowed=sqlx::query_scalar::<_,bool>(r#"
        SELECT EXISTS(SELECT 1 FROM oa_payment_confirmations p JOIN attachments f ON f.customer_id=p.customer_id
            WHERE f.id=$1 AND f.id=ANY(p.receipt_ids) AND ($2 OR p.actor_id=$3
                OR EXISTS(SELECT 1 FROM approvals a WHERE a.id=p.approval_id AND a.applicant_id=$3)))
            OR EXISTS(SELECT 1 FROM oa_seals s WHERE s.owner_id=$3 AND (s.license_id=$1 OR s.image_id=$1))
    "#).bind(file_id).bind(actor_can_manage(actor)).bind(&actor.id).fetch_one(pool).await?;
    Ok(allowed)
}

pub(crate) async fn maintenance(state: &AppState) -> Result<(), ApiError> {
    let files = sqlx::query_scalar::<_, String>(
        "SELECT file_id FROM oa_file_cleanup ORDER BY created_at LIMIT 25",
    )
    .fetch_all(&state.pool)
    .await?;
    for file in files {
        if let Err(error) = tokio::fs::remove_file(state.uploads.join(&file)).await {
            if error.kind() != std::io::ErrorKind::NotFound {
                continue;
            }
        }
        sqlx::query("DELETE FROM oa_file_cleanup WHERE file_id=$1")
            .bind(file)
            .execute(&state.pool)
            .await?;
    }
    let mut tx = state.pool.begin().await?;
    let due=sqlx::query_as::<_,(String,String,String,Value)>(r#"
        SELECT w.customer_id,w.owner_id,w.id,w.data FROM oa_utilities w JOIN users u ON u.id=w.owner_id
        WHERE w.kind='schedules' AND u.active AND w.data->>'notifiedAt' IS NULL
          AND ((w.data->>'date'||' '||w.data->>'time')::timestamp AT TIME ZONE (w.data->>'timezone')) <= now()
        ORDER BY w.created_at LIMIT 25 FOR UPDATE OF w
    "#).fetch_all(&mut *tx).await?;
    for (customer, user, id, data) in due {
        crate::notifications::enqueue(
            &mut tx,
            &customer,
            &user,
            None,
            "日程提醒",
            &text(&data, "title"),
        )
        .await?;
        sqlx::query("UPDATE oa_utilities SET data=data || jsonb_build_object('notifiedAt',now()) WHERE customer_id=$1 AND id=$2 AND kind='schedules'")
            .bind(customer).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn seed_demo(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::raw_sql(r#"
        INSERT INTO customers(id,name) VALUES ('yunqi','云栖科技'),('xinghe','星河实业'),('yuanshan','远山集团')
        ON CONFLICT DO NOTHING;
        INSERT INTO oa_clients(customer_id,id,owner_id,basis,contact) VALUES
          ('beijing','yunqi','bj-zhouning','项目合作沟通','王经理'),
          ('beijing','xinghe','bj-linyuan','项目验收材料','李经理'),
          ('beijing','yuanshan','bj-zhouning','维护已交付项目','陈经理')
        ON CONFLICT DO NOTHING;
        INSERT INTO oa_projects(customer_id,id,owner_id,name,stage,summary,risk,closed) VALUES
          ('beijing','p1','bj-zhouning','云栖数字化项目','方案确认','接口范围仍待确认','合同审批尚在办理',false),
          ('beijing','p2','bj-linyuan','星河园区建设项目','验收准备','已形成验收清单','待核对验收材料',false),
          ('beijing','p3','bj-zhouning','远山一期','已关闭','已交付','',true)
        ON CONFLICT DO NOTHING;
        INSERT INTO oa_project_clients(customer_id,project_id,client_id) VALUES
          ('beijing','p1','yunqi'),('beijing','p2','xinghe'),('beijing','p3','yuanshan') ON CONFLICT DO NOTHING;
        INSERT INTO oa_contracts(customer_id,id,number,name,owner_id,client_id,project_id,amount,first_amount,first_date,basis,next_step,risk,history) VALUES
         ('beijing','contract-q1','HT-2026-081','数字化服务合同','bj-zhouning','yunqi','p1',26800000,8040000,'2026-12-20','演示合同材料','跟进合同审批','回款待核实','[{"at":"2026-11-07T09:20:00+08:00","by":"周宁","action":"登记合同"}]'),
         ('beijing','contract-q2','HT-2026-063','采购服务合同','bj-linyuan','xinghe','p2',15600000,4680000,'2026-12-23','演示合同材料','核对验收依据','回款待核实','[{"at":"2026-11-06T16:10:00+08:00","by":"林予安","action":"登记合同"}]')
        ON CONFLICT DO NOTHING;
        INSERT INTO oa_followups(customer_id,client_id,id,project_id,actor_id,result,next_step) VALUES
         ('beijing','xinghe','f1','p2','bj-linyuan','待验收材料齐备','核对验收材料'),
         ('beijing','yuanshan','f2','p3','bj-zhouning','维护已交付项目','跟进使用反馈')
        ON CONFLICT DO NOTHING;
        INSERT INTO oa_utilities(customer_id,id,kind,owner_id,data) VALUES
         ('beijing','guide','knowledge','bj-linyuan','{"title":"OAI 审批操作指引","body":"选择流程，填写必填信息并提交。当前办理人可在待处理中查看。","status":"published"}'),
         ('beijing','sample','reports','bj-linyuan','{"title":"项目阶段小结","body":"项目已形成验收清单，待核对材料。","status":"sent","recipientId":"bj-zhouning"}')
        ON CONFLICT DO NOTHING;
    "#).execute(&mut *tx).await?;
    tx.commit().await
}
