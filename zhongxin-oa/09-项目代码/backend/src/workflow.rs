#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_nested_branch_rejoins_once() {
        let nodes = json!([
            {"id":"branch","type":"condition","label":"金额","fieldId":"amount","operator":"gte","value":"1000000.01","yes":[
                {"id":"nested","type":"condition","label":"签署","fieldId":"note","operator":"empty","yes":[
                    {"id":"large","type":"approval","label":"大额审批","approverId":"a"}
                ],"no":[]}
            ],"no":[{"id":"small","type":"approval","label":"常规审批","approverId":"b"}]},
            {"id":"common","type":"approval","label":"归档","approverId":"c"}
        ]);
        let nodes = serde_json::from_value::<Vec<Node>>(nodes).unwrap();
        let ids = |values| {
            resolve_steps(&nodes, &values, &HashSet::from(["amount"]))
                .into_iter()
                .map(|step| step.0.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(json!({"amount":"1000000.01"})), ["large", "common"]);
        assert_eq!(ids(json!({"amount":"1000000.00"})), ["small", "common"]);
        assert_eq!(
            ids(json!({"amount":"1000000.01","note":"已签署"})),
            ["common"]
        );
    }

    #[test]
    fn numeric_looking_text_is_compared_as_text() {
        let nodes = serde_json::from_value::<Vec<Node>>(json!([
            {"id":"branch","type":"condition","label":"编号","fieldId":"code","operator":"eq","value":"01",
             "yes":[{"id":"matched","type":"approval","label":"核对","approverId":"a"}],"no":[]}
        ])).unwrap();
        assert!(resolve_steps(&nodes, &json!({"code":"1"}), &HashSet::new()).is_empty());
    }

    #[test]
    fn required_attachment_rejects_empty_list() {
        let fields = serde_json::from_value::<Vec<Field>>(json!([
            {"id":"title","label":"申请标题","type":"text","required":true},
            {"id":"evidence","label":"业务附件","type":"attachment","required":true}
        ]))
        .unwrap();
        assert!(validate_values(&fields, "测试", &json!({"evidence":[]})).is_err());
        assert!(validate_values(&fields, "测试", &json!({"evidence":["file-id"]})).is_ok());
    }
}

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
};

use crate::{
    AppState,
    api::{ApiError, ApiResult, id, required},
    auth::{Actor, scope},
    notifications,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/customers/{customer}/flows", get(flows).post(create_flow))
        .route(
            "/customers/{customer}/flows/{id}",
            get(get_flow).merge(put(save_flow)).patch(toggle_flow),
        )
        .route(
            "/customers/{customer}/approvals",
            get(approvals).post(submit),
        )
        .route("/customers/{customer}/approvals/{id}", get(detail))
        .route(
            "/customers/{customer}/approvals/{id}/decision",
            post(decide),
        )
        .route("/customers/{customer}/approvals/{id}/remind", post(remind))
}

#[derive(Deserialize)]
struct Field {
    id: String,
    label: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    required: bool,
    #[serde(default)]
    options: Vec<String>,
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum Node {
    Approval {
        id: String,
        label: String,
        #[serde(default)]
        approver_id: Option<String>,
    },
    Condition {
        id: String,
        label: String,
        field_id: String,
        operator: String,
        #[serde(default)]
        value: Value,
        yes: Vec<Node>,
        no: Vec<Node>,
    },
}

fn blank(value: &Value) -> bool {
    value.is_null()
        || value.as_str().is_some_and(|text| text.trim().is_empty())
        || value.as_array().is_some_and(Vec::is_empty)
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(boolean) => Some(boolean.to_string()),
        _ => None,
    }
}

fn number(value: &Value) -> Option<Decimal> {
    let value = scalar(value)?;
    Decimal::from_str_exact(&value)
        .or_else(|_| Decimal::from_scientific(&value))
        .ok()
}

fn matches_rule(operator: &str, actual: &Value, target: &Value, numeric: bool) -> bool {
    if operator == "empty" {
        return blank(actual);
    }
    if blank(actual) {
        return false;
    }
    let both = numeric
        .then(|| number(actual).zip(number(target)))
        .flatten();
    match operator {
        "eq" => both.map_or_else(
            || scalar(actual) == scalar(target),
            |(left, right)| left == right,
        ),
        "ne" => both.map_or_else(
            || scalar(actual) != scalar(target),
            |(left, right)| left != right,
        ),
        "gt" => both.is_some_and(|(left, right)| left > right),
        "gte" => both.is_some_and(|(left, right)| left >= right),
        "lt" => both.is_some_and(|(left, right)| left < right),
        "lte" => both.is_some_and(|(left, right)| left <= right),
        _ => false,
    }
}

fn resolve_steps<'a>(
    nodes: &'a [Node],
    values: &Value,
    numeric_ids: &HashSet<&str>,
) -> Vec<(&'a str, &'a str, &'a str)> {
    let mut steps = Vec::new();
    for node in nodes {
        match node {
            Node::Approval {
                id,
                label,
                approver_id,
            } => {
                if let Some(approver) = approver_id {
                    steps.push((id.as_str(), label.as_str(), approver.as_str()));
                }
            }
            Node::Condition {
                field_id,
                operator,
                value,
                yes,
                no,
                ..
            } => {
                let branch = if matches_rule(
                    operator,
                    &values[field_id],
                    value,
                    numeric_ids.contains(field_id.as_str()),
                ) {
                    yes
                } else {
                    no
                };
                steps.extend(resolve_steps(branch, values, numeric_ids));
            }
        }
    }
    steps
}

fn money(value: &Value) -> Option<Decimal> {
    let value = scalar(value)?;
    let (units, cents) = value.split_once('.').unwrap_or((&value, ""));
    if units.is_empty()
        || !units.bytes().all(|byte| byte.is_ascii_digit())
        || cents.len() > 2
        || !cents.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let amount = Decimal::from_str(value.as_str()).ok()?;
    (amount <= Decimal::new(i64::MAX, 2)).then_some(amount)
}

fn validate_values(fields: &[Field], title: &str, submitted: &Value) -> Result<Value, ApiError> {
    let submitted = submitted
        .as_object()
        .ok_or_else(|| ApiError::bad("表单内容必须为对象"))?;
    let mut values = Map::new();
    for field in fields {
        let value = submitted.get(&field.id).cloned().unwrap_or(Value::Null);
        let value = if field.id == "title" {
            json!(title)
        } else {
            value
        };
        if blank(&value) {
            if field.required {
                return Err(ApiError::bad(format!("请填写{}", field.label)));
            }
            continue;
        }
        let valid = match field.kind.as_str() {
            "text" | "textarea" => value
                .as_str()
                .is_some_and(|text| text.chars().count() <= 10000 && !text.contains('\0')),
            "date" => value
                .as_str()
                .is_some_and(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()),
            "number" => number(&value).is_some(),
            "money" => money(&value).is_some(),
            "select" => value
                .as_str()
                .is_some_and(|choice| field.options.iter().any(|option| option == choice)),
            "attachment" => value.as_array().is_some_and(|files| {
                files.len() <= 20
                    && files.iter().all(|file| {
                        file.as_str()
                            .is_some_and(|id| id.len() <= 100 && !id.is_empty())
                    })
            }),
            _ => false,
        };
        if !valid {
            return Err(ApiError::bad(format!("{}的格式无效", field.label)));
        }
        let normalized = if field.kind == "money" {
            json!(money(&value).ok_or_else(ApiError::internal)?.to_string())
        } else {
            value
        };
        values.insert(field.id.clone(), normalized);
    }
    Ok(Value::Object(values))
}

#[derive(Clone, FromRow)]
struct Flow {
    id: String,
    key: String,
    name: String,
    category: String,
    description: String,
    enabled: bool,
    public: bool,
    version: i32,
    preset: bool,
    fields: Value,
    nodes: Value,
}

impl Flow {
    fn value(&self) -> Value {
        json!({"id":self.id,"key":self.key,"name":self.name,"category":self.category,"description":self.description,
            "enabled":self.enabled,"public":self.public,"version":self.version,"preset":self.preset,"fields":self.fields,"nodes":self.nodes})
    }
    fn definition(&self) -> Value {
        json!({"fields":self.fields,"nodes":self.nodes,"key":self.key,"name":self.name,"category":self.category,"description":self.description})
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FlowInput {
    name: String,
    category: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    public: bool,
    fields: Value,
    nodes: Value,
    template_id: Option<String>,
    version: Option<i32>,
}

#[derive(Deserialize)]
struct FlowToggle {
    enabled: Option<bool>,
    public: Option<bool>,
}

const CATEGORIES: [&str; 3] = ["日常业务", "人事", "公司治理与经营"];

fn definition_fields(value: &Value) -> Result<Vec<Field>, ApiError> {
    let fields: Vec<Field> =
        serde_json::from_value(value.clone()).map_err(|_| ApiError::bad("流程表单字段格式无效"))?;
    let mut ids = HashSet::new();
    if fields.len() > 100 {
        return Err(ApiError::bad("申请表单最多支持 100 个字段"));
    }
    for field in &fields {
        required(&field.id, "字段标识", 120)?;
        required(&field.label, "字段名称", 120)?;
        if !ids.insert(&field.id) {
            return Err(ApiError::bad("申请字段标识重复"));
        }
        if !matches!(
            field.kind.as_str(),
            "text" | "textarea" | "number" | "money" | "date" | "select" | "attachment"
        ) {
            return Err(ApiError::bad("申请字段类型无效"));
        }
        if field.id == "title" && field.kind != "text" {
            return Err(ApiError::bad("申请标题须使用单行文字"));
        }
    }
    Ok(fields)
}

fn definition_nodes(value: &Value) -> Result<Vec<Node>, ApiError> {
    serde_json::from_value(value.clone()).map_err(|_| ApiError::bad("流程节点格式无效"))
}

fn validate_nodes<'a>(
    nodes: &'a [Node],
    fields: &[Field],
    ids: &mut HashSet<&'a str>,
    approvers: &mut HashSet<&'a str>,
    publish: bool,
    depth: usize,
) -> Result<(), ApiError> {
    if depth > 12 {
        return Err(ApiError::bad("流程条件最多嵌套 12 层"));
    }
    for node in nodes {
        let (id, label) = match node {
            Node::Approval { id, label, .. } | Node::Condition { id, label, .. } => (id, label),
        };
        required(id, "节点标识", 120)?;
        required(label, "节点名称", 120)?;
        if !ids.insert(id.as_str()) || ids.len() > 200 {
            return Err(ApiError::bad("节点标识重复或节点超过 200 个"));
        }
        match node {
            Node::Approval { approver_id, .. } => {
                if let Some(approver) = approver_id.as_deref().filter(|id| !id.is_empty()) {
                    approvers.insert(approver);
                } else if publish {
                    return Err(ApiError::bad(format!("请为「{label}」选择办理人")));
                }
            }
            Node::Condition {
                field_id,
                operator,
                value,
                yes,
                no,
                ..
            } => {
                if !matches!(
                    operator.as_str(),
                    "eq" | "ne" | "gt" | "gte" | "lt" | "lte" | "empty"
                ) {
                    return Err(ApiError::bad(format!("「{label}」的条件运算符无效")));
                }
                let field = fields.iter().find(|field| &field.id == field_id);
                if publish {
                    let field = field
                        .ok_or_else(|| ApiError::bad(format!("请为「{label}」选择申请字段")))?;
                    if matches!(operator.as_str(), "gt" | "gte" | "lt" | "lte")
                        && (!matches!(field.kind.as_str(), "number" | "money")
                            || number(value).is_none())
                    {
                        return Err(ApiError::bad(format!(
                            "「{label}」的比较条件需要数值字段与比较值"
                        )));
                    }
                    if matches!(operator.as_str(), "eq" | "ne") && scalar(value).is_none() {
                        return Err(ApiError::bad(format!("请设置「{label}」的比较值")));
                    }
                }
                validate_nodes(yes, fields, ids, approvers, publish, depth + 1)?;
                validate_nodes(no, fields, ids, approvers, publish, depth + 1)?;
            }
        }
    }
    Ok(())
}

async fn validate_flow(
    connection: &mut PgConnection,
    customer: &str,
    flow: &Flow,
) -> Result<(), ApiError> {
    let fields = definition_fields(&flow.fields)?;
    let nodes = definition_nodes(&flow.nodes)?;
    let mut used = HashSet::new();
    validate_nodes(
        &nodes,
        &fields,
        &mut HashSet::new(),
        &mut used,
        flow.enabled,
        0,
    )?;
    if flow.enabled {
        if used.is_empty() {
            return Err(ApiError::bad("启用流程前至少配置一个审批节点"));
        }
        if fields
            .iter()
            .any(|field| field.kind == "select" && field.options.is_empty())
        {
            return Err(ApiError::bad("请选择项字段需要至少一个选项"));
        }
    }
    let approvers: Vec<_> = used.into_iter().collect();
    if !approvers.is_empty() {
        let matched: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM users WHERE customer_id=$1 AND id=ANY($2) AND (active OR NOT $3)",
        )
        .bind(customer)
        .bind(&approvers)
        .bind(flow.enabled)
        .fetch_one(connection)
        .await?;
        if matched as usize != approvers.len() {
            return Err(ApiError::bad("办理人必须是当前客户的有效成员"));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FlowQuery {
    search: Option<String>,
    category: Option<String>,
    enabled: Option<bool>,
}

async fn flows(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Query(query): Query<FlowQuery>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let flows: Vec<Flow> = sqlx::query_as(
        "SELECT * FROM flows WHERE customer_id=$1 AND ($2 OR preset OR (enabled AND public))
         AND ($3::text IS NULL OR category=$3) AND ($4::boolean IS NULL OR enabled=$4)
         AND ($5::text IS NULL OR strpos(lower(name||' '||category||' '||description),lower($5))>0)
         ORDER BY CASE category WHEN '日常业务' THEN 0 WHEN '人事' THEN 1 ELSE 2 END,preset DESC,id",
    ).bind(&customer).bind(actor.has("flows")).bind(query.category).bind(query.enabled).bind(query.search)
        .fetch_all(&state.pool).await?;
    Ok(Json(
        json!({"items":flows.iter().map(Flow::value).collect::<Vec<_>>()}),
    ))
}

async fn get_flow(
    State(state): State<AppState>,
    Path((customer, flow_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let flow: Flow = sqlx::query_as("SELECT * FROM flows WHERE customer_id=$1 AND id=$2 AND ($3 OR preset OR (enabled AND public))")
        .bind(customer).bind(flow_id).bind(actor.has("flows")).fetch_one(&state.pool).await?;
    Ok(Json(flow.value()))
}

fn apply_input(flow: &mut Flow, input: FlowInput) -> Result<(), ApiError> {
    flow.name = required(&input.name, "流程名称", 120)?;
    if !CATEGORIES.contains(&input.category.as_str()) {
        return Err(ApiError::bad("业务分类无效"));
    }
    if input.description.chars().count() > 2000 || input.description.contains('\0') {
        return Err(ApiError::bad("流程说明最多 2000 个字符"));
    }
    flow.category = input.category;
    flow.description = input.description;
    flow.enabled = input.enabled;
    flow.public = input.public;
    flow.fields = input.fields;
    flow.nodes = input.nodes;
    Ok(())
}

async fn create_flow(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Json(input): Json<FlowInput>,
) -> ApiResult {
    scope(&state, &headers, &customer).await?.require("flows")?;
    let flow_id = id();
    let mut tx = state.pool.begin().await?;
    let key = if let Some(template_id) = &input.template_id {
        sqlx::query_scalar("SELECT key FROM flows WHERE customer_id=$1 AND id=$2 AND preset")
            .bind(&customer)
            .bind(template_id)
            .fetch_one(&mut *tx)
            .await?
    } else {
        flow_id.clone()
    };
    let mut flow = Flow {
        id: flow_id,
        key,
        name: String::new(),
        category: String::new(),
        description: String::new(),
        enabled: false,
        public: false,
        version: 0,
        preset: false,
        fields: json!([]),
        nodes: json!([]),
    };
    apply_input(&mut flow, input)?;
    validate_flow(&mut tx, &customer, &flow).await?;
    sqlx::query("INSERT INTO flows(customer_id,id,key,name,category,description,enabled,public,fields,nodes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(&customer).bind(&flow.id).bind(&flow.key).bind(&flow.name).bind(&flow.category).bind(&flow.description)
        .bind(flow.enabled).bind(flow.public).bind(&flow.fields).bind(&flow.nodes).execute(&mut *tx).await?;
    publish(&mut tx, &customer, &mut flow).await?;
    tx.commit().await?;
    Ok(Json(flow.value()))
}

async fn locked_flow(
    connection: &mut PgConnection,
    customer: &str,
    flow: &str,
) -> Result<Flow, ApiError> {
    Ok(
        sqlx::query_as("SELECT * FROM flows WHERE customer_id=$1 AND id=$2 FOR UPDATE")
            .bind(customer)
            .bind(flow)
            .fetch_one(connection)
            .await?,
    )
}

async fn publish(
    connection: &mut PgConnection,
    customer: &str,
    flow: &mut Flow,
) -> Result<(), ApiError> {
    if flow.enabled {
        let definition = flow.definition();
        let previous: Option<Value> = sqlx::query_scalar("SELECT definition FROM flow_versions WHERE customer_id=$1 AND flow_id=$2 AND version=$3")
            .bind(customer).bind(&flow.id).bind(flow.version).fetch_optional(&mut *connection).await?;
        if previous.as_ref() != Some(&definition) {
            flow.version += 1;
            sqlx::query("INSERT INTO flow_versions(customer_id,flow_id,version,definition) VALUES($1,$2,$3,$4)")
                .bind(customer).bind(&flow.id).bind(flow.version).bind(definition).execute(&mut *connection).await?;
        }
    }
    sqlx::query("UPDATE flows SET name=$3,category=$4,description=$5,enabled=$6,public=$7,version=$8,fields=$9,nodes=$10 WHERE customer_id=$1 AND id=$2")
        .bind(customer).bind(&flow.id).bind(&flow.name).bind(&flow.category).bind(&flow.description).bind(flow.enabled)
        .bind(flow.public).bind(flow.version).bind(&flow.fields).bind(&flow.nodes).execute(connection).await?;
    Ok(())
}

async fn save_flow(
    State(state): State<AppState>,
    Path((customer, flow_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(input): Json<FlowInput>,
) -> ApiResult {
    scope(&state, &headers, &customer).await?.require("flows")?;
    let mut tx = state.pool.begin().await?;
    let mut flow = locked_flow(&mut tx, &customer, &flow_id).await?;
    if input.version.is_some_and(|version| version != flow.version) {
        return Err(ApiError::conflict("流程已更新，请刷新后重试"));
    }
    apply_input(&mut flow, input)?;
    validate_flow(&mut tx, &customer, &flow).await?;
    publish(&mut tx, &customer, &mut flow).await?;
    tx.commit().await?;
    Ok(Json(flow.value()))
}

async fn toggle_flow(
    State(state): State<AppState>,
    Path((customer, flow_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(input): Json<FlowToggle>,
) -> ApiResult {
    scope(&state, &headers, &customer).await?.require("flows")?;
    let mut tx = state.pool.begin().await?;
    let mut flow = locked_flow(&mut tx, &customer, &flow_id).await?;
    flow.enabled = input.enabled.unwrap_or(flow.enabled);
    flow.public = input.public.unwrap_or(flow.public);
    if input.enabled == Some(true) {
        validate_flow(&mut tx, &customer, &flow).await?;
    }
    publish(&mut tx, &customer, &mut flow).await?;
    tx.commit().await?;
    Ok(Json(flow.value()))
}

#[derive(FromRow)]
struct Approval {
    id: String,
    customer_id: String,
    flow_id: String,
    version: i32,
    flow_key: String,
    flow_name: String,
    number: String,
    title: String,
    applicant_id: String,
    applicant_name: String,
    project_id: Option<String>,
    status: String,
    values_json: Value,
    definition: Value,
    round: i32,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(FromRow)]
struct Step {
    position: i32,
    node_id: String,
    label: String,
    approver_id: String,
    approver_name: String,
    active: bool,
    status: String,
}

#[derive(FromRow)]
struct History {
    action: String,
    actor_name: String,
    created_at: chrono::DateTime<chrono::Utc>,
    comment: String,
}

impl Approval {
    fn summary(&self) -> Value {
        json!({
            "id":self.id,"number":self.number,"title":self.title,"flowId":self.flow_id,"flowKey":self.flow_key,"flowName":self.flow_name,
            "version":self.version,"status":self.status,"applicantId":self.applicant_id,"applicantName":self.applicant_name,
            "projectId":self.project_id,"createdAt":self.created_at,"round":self.round,"values":self.values_json
        })
    }
}

async fn approval_json(
    pool: &PgPool,
    actor: &Actor,
    approval: Approval,
) -> Result<Value, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let approval: Approval = sqlx::query_as("SELECT * FROM approvals WHERE id=$1")
        .bind(approval.id)
        .fetch_one(&mut *tx)
        .await?;
    let steps: Vec<Step> = sqlx::query_as(
        "SELECT s.*,u.active FROM approval_steps s JOIN users u ON u.id=s.approver_id WHERE s.approval_id=$1 ORDER BY s.position",
    ).bind(&approval.id).fetch_all(&mut *tx).await?;
    let history: Vec<History> = sqlx::query_as("SELECT action,actor_name,created_at,comment FROM approval_history WHERE approval_id=$1 ORDER BY id")
        .bind(&approval.id).fetch_all(&mut *tx).await?;
    let cc_ids: Vec<String> =
        sqlx::query_scalar("SELECT user_id FROM approval_cc WHERE approval_id=$1 ORDER BY user_id")
            .bind(&approval.id)
            .fetch_all(&mut *tx)
            .await?;
    let attachments: Vec<(String,String,String,i64)> = sqlx::query_as(
        "SELECT f.id,f.name,f.content_type,f.size FROM approval_attachments a JOIN attachments f ON f.id=a.attachment_id WHERE a.approval_id=$1 ORDER BY f.name",
    ).bind(&approval.id).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let mut result = approval.summary();
    let current = steps.iter().find(|step| step.status == "pending");
    result["ccIds"] = json!(cc_ids);
    result["fields"] = approval.definition["fields"].clone();
    result["nodes"] = approval.definition["nodes"].clone();
    result["steps"] = json!(steps.iter().map(|step| json!({
        "id":step.node_id,"label":step.label,"approverId":step.approver_id,"approverName":step.approver_name,"active":step.active,"approverActive":step.active,"status":step.status
    })).collect::<Vec<_>>());
    result["history"] = json!(history.iter().map(|entry| json!({
        "action":entry.action,"by":entry.actor_name,"at":entry.created_at,"comment":entry.comment
    })).collect::<Vec<_>>());
    result["attachments"] = json!(attachments.iter().map(|(id,name,mime,size)| json!({
        "id":id,"name":name,"contentType":mime,"size":size,"url":format!("/api/v1/customers/{}/files/{id}",approval.customer_id)
    })).collect::<Vec<_>>());
    result["canDecide"] =
        json!(current.is_some_and(|step| step.active && step.approver_id == actor.id));
    result["canRemind"] = json!(
        current.is_some_and(|step| step.active)
            && (actor.id == approval.applicant_id || sees_customer_records(actor))
    );
    result["currentApproverName"] = json!(current.map(|step| step.approver_name.as_str()));
    result["currentStepId"] = json!(current.map(|step| step.node_id.as_str()));
    Ok(result)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApprovalInput {
    flow_id: String,
    version: i32,
    title: String,
    #[serde(default = "empty_values")]
    values: Value,
    project_id: Option<String>,
    request_id: Option<String>,
    #[serde(default)]
    cc_ids: Vec<String>,
}

fn empty_values() -> Value {
    json!({})
}

async fn expected_project(
    connection: &mut PgConnection,
    actor: &Actor,
    project_id: &str,
) -> Result<(), ApiError> {
    let (owner, closed): (String, bool) = sqlx::query_as(
        "SELECT owner_id,closed FROM oa_projects WHERE customer_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(&actor.customer_id)
    .bind(project_id)
    .fetch_one(connection)
    .await?;
    if !(actor.has("enterprise") || (actor.has("projects") && actor.id == owner)) {
        return Err(ApiError::forbidden());
    }
    if closed {
        return Err(ApiError::bad("已关闭项目不能新增审批"));
    }
    Ok(())
}

async fn submit(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Json(input): Json<ApprovalInput>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let approval = submit_approval(&state, &actor, input).await?;
    Ok(Json(approval_json(&state.pool, &actor, approval).await?))
}

async fn submit_approval(
    state: &AppState,
    actor: &Actor,
    input: ApprovalInput,
) -> Result<Approval, ApiError> {
    let customer = actor.customer_id.as_str();
    let request_id = input
        .request_id
        .as_deref()
        .map(|value| required(value, "提交编号", 120))
        .transpose()?;
    let mut tx = state.pool.begin().await?;
    if let Some(key) = &request_id {
        // Serialize retries of the same request even when they come through different flow IDs.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
            .bind(format!("approval:{customer}:{}:{key}", actor.id))
            .execute(&mut *tx)
            .await?;
        let found: Option<Approval> = sqlx::query_as(
            "SELECT * FROM approvals WHERE customer_id=$1 AND applicant_id=$2 AND request_id=$3",
        )
        .bind(&customer)
        .bind(&actor.id)
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(approval) = found {
            tx.commit().await?;
            return Ok(approval);
        }
    }
    let active: Option<bool> = sqlx::query_scalar("SELECT active FROM users WHERE id=$1 FOR SHARE")
        .bind(&actor.id)
        .fetch_optional(&mut *tx)
        .await?;
    if active != Some(true) {
        return Err(ApiError::unauthorized());
    }
    let flow: Flow = sqlx::query_as("SELECT * FROM flows WHERE customer_id=$1 AND id=$2 FOR SHARE")
        .bind(&customer)
        .bind(&input.flow_id)
        .fetch_one(&mut *tx)
        .await?;
    if !flow.enabled || !flow.public {
        return Err(ApiError::bad("该流程尚未向员工开放"));
    }
    if flow.version != input.version {
        return Err(ApiError::conflict("流程版本已更新，请重新打开申请表"));
    }
    if let Some(project) = input.project_id.as_deref() {
        expected_project(&mut tx, &actor, project).await?;
    }
    let mut cc_ids = input
        .cc_ids
        .iter()
        .map(|id| required(id, "抄送成员", 120))
        .collect::<Result<Vec<_>, _>>()?;
    cc_ids.sort_unstable();
    cc_ids.dedup();
    if cc_ids.len() > 20 {
        return Err(ApiError::bad("最多可抄送 20 位成员"));
    }
    if !cc_ids.is_empty() {
        let eligible: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM users WHERE customer_id=$1 AND active AND id=ANY($2) FOR SHARE",
        )
        .bind(customer)
        .bind(&cc_ids)
        .fetch_all(&mut *tx)
        .await?;
        if eligible.len() != cc_ids.len() {
            return Err(ApiError::bad("抄送成员必须是当前客户的在用账号"));
        }
    }
    let title = required(&input.title, "申请标题", 200)?;
    let definition: Value = sqlx::query_scalar(
        "SELECT definition FROM flow_versions WHERE customer_id=$1 AND flow_id=$2 AND version=$3",
    )
    .bind(&customer)
    .bind(&input.flow_id)
    .bind(flow.version)
    .fetch_one(&mut *tx)
    .await?;
    let fields = definition_fields(&definition["fields"])?;
    let nodes = definition_nodes(&definition["nodes"])?;
    let values = validate_values(&fields, &title, &input.values)?;
    let numeric_ids = fields
        .iter()
        .filter(|field| matches!(field.kind.as_str(), "money" | "number"))
        .map(|field| field.id.as_str())
        .collect();
    let resolved = resolve_steps(&nodes, &values, &numeric_ids);
    let attachment_ids = fields
        .iter()
        .filter(|field| field.kind == "attachment")
        .flat_map(|field| {
            values[&field.id]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
        })
        .collect::<HashSet<_>>();
    let attachment_ids: Vec<_> = attachment_ids.into_iter().collect();
    let checks: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attachments WHERE customer_id=$1 AND owner_id=$2 AND id=ANY($3)",
    )
    .bind(&customer)
    .bind(&actor.id)
    .bind(&attachment_ids)
    .fetch_one(&mut *tx)
    .await?;
    if checks as usize != attachment_ids.len() {
        return Err(ApiError::bad("存在无权使用或已经失效的附件"));
    }
    let approver_ids = resolved.iter().map(|(_, _, id)| *id).collect::<Vec<_>>();
    let names: HashMap<String, String> = sqlx::query_as::<_, (String, String)>(
        "SELECT id,name FROM users WHERE customer_id=$1 AND id=ANY($2)",
    )
    .bind(&customer)
    .bind(&approver_ids)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let approval_id = id();
    let inserted: Approval = sqlx::query_as(
        "INSERT INTO approvals(id,customer_id,flow_id,version,flow_key,flow_name,number,title,applicant_id,applicant_name,project_id,status,values_json,definition,request_id)
         VALUES($1,$2,$3,$4,$5,$6,'SP-'||to_char(now(),'YYYYMMDD')||'-'||nextval('approval_number'),$7,$8,$9,$10,$11,$12,$13,$14) RETURNING *",
    ).bind(&approval_id).bind(&customer).bind(&flow.id).bind(flow.version).bind(&flow.key).bind(&flow.name).bind(&title)
      .bind(&actor.id).bind(&actor.name).bind(input.project_id).bind(if resolved.is_empty() { "approved" } else { "pending" })
      .bind(&values).bind(definition).bind(request_id).fetch_one(&mut *tx).await?;
    for (position, (node_id, label, approver_id)) in resolved.iter().enumerate() {
        let approver_name = names.get(*approver_id).ok_or_else(ApiError::internal)?;
        sqlx::query("INSERT INTO approval_steps(approval_id,position,node_id,label,approver_id,approver_name,status) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(&approval_id).bind(position as i32).bind(node_id).bind(label).bind(approver_id).bind(approver_name)
            .bind(if position == 0 { "pending" } else { "waiting" }).execute(&mut *tx).await?;
    }
    sqlx::query("INSERT INTO approval_attachments(customer_id,approval_id,attachment_id) SELECT $1,$2,unnest($3::text[])")
        .bind(&customer).bind(&approval_id).bind(&attachment_ids).execute(&mut *tx).await?;
    if !cc_ids.is_empty() {
        sqlx::query("INSERT INTO approval_cc(approval_id,user_id) SELECT $1,unnest($2::text[])")
            .bind(&approval_id)
            .bind(&cc_ids)
            .execute(&mut *tx)
            .await?;
        for recipient in &cc_ids {
            notifications::enqueue(
                &mut tx,
                customer,
                recipient,
                Some((&approval_id, None)),
                "审批抄送",
                &title,
            )
            .await?;
        }
    }
    sqlx::query("INSERT INTO approval_history(approval_id,action,actor_id,actor_name) VALUES($1,'submit',$2,$3)")
        .bind(&approval_id).bind(&actor.id).bind(&actor.name).execute(&mut *tx).await?;
    if let Some((_, _, approver_id)) = resolved.first() {
        notifications::enqueue(
            &mut tx,
            &customer,
            approver_id,
            Some((&approval_id, Some(0))),
            "待处理审批",
            &title,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(inserted)
}

const VISIBLE_SQL: &str = "
    ($3 OR a.applicant_id=$2 OR EXISTS(SELECT 1 FROM approval_steps s WHERE s.approval_id=a.id AND s.approver_id=$2)
    OR EXISTS(SELECT 1 FROM approval_cc c WHERE c.approval_id=a.id AND c.user_id=$2)
    OR EXISTS(SELECT 1 FROM oa_projects p WHERE p.customer_id=a.customer_id AND p.id=a.project_id AND p.owner_id=$2 AND $4))";

fn sees_customer_records(actor: &Actor) -> bool {
    actor.role == "hq_admin" || actor.has("enterprise")
}

async fn visible_approval(
    pool: &PgPool,
    actor: &Actor,
    approval_id: &str,
) -> Result<Approval, ApiError> {
    let sql =
        format!("SELECT a.* FROM approvals a WHERE a.customer_id=$1 AND a.id=$5 AND {VISIBLE_SQL}");
    Ok(sqlx::query_as(&sql)
        .bind(&actor.customer_id)
        .bind(&actor.id)
        .bind(sees_customer_records(actor))
        .bind(actor.has("projects"))
        .bind(approval_id)
        .fetch_one(pool)
        .await?)
}

pub(crate) async fn can_download(
    pool: &PgPool,
    actor: &Actor,
    file_id: &str,
) -> Result<bool, ApiError> {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM approval_attachments aa JOIN approvals a ON a.id=aa.approval_id
        WHERE aa.customer_id=$1 AND aa.attachment_id=$5 AND {VISIBLE_SQL})");
    Ok(sqlx::query_scalar(&sql)
        .bind(&actor.customer_id)
        .bind(&actor.id)
        .bind(sees_customer_records(actor))
        .bind(actor.has("projects"))
        .bind(file_id)
        .fetch_one(pool)
        .await?)
}

async fn detail(
    State(state): State<AppState>,
    Path((customer, approval_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let approval = visible_approval(&state.pool, &actor, &approval_id).await?;
    Ok(Json(approval_json(&state.pool, &actor, approval).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApprovalQuery {
    view: Option<String>,
    search: Option<String>,
    project_id: Option<String>,
    page: Option<u32>,
    page_size: Option<u32>,
}

#[derive(FromRow)]
struct ApprovalListRow {
    #[sqlx(flatten)]
    approval: Approval,
    pending: bool,
    mine: bool,
    processed: bool,
    cc: bool,
    history: bool,
    current_approver_name: Option<String>,
}

async fn approvals(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ApprovalQuery>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    if query
        .view
        .as_deref()
        .is_some_and(|view| !matches!(view, "pending" | "mine" | "processed" | "cc" | "history"))
    {
        return Err(ApiError::bad("审批列表范围无效"));
    }
    let sql = format!(
        "SELECT a.*,(s.approver_id=$2) IS TRUE AS pending,a.applicant_id=$2 AS mine,
             EXISTS(SELECT 1 FROM approval_history h WHERE h.approval_id=a.id AND h.actor_id=$2 AND h.action IN('approve','reject')) AS processed,
             EXISTS(SELECT 1 FROM approval_cc c WHERE c.approval_id=a.id AND c.user_id=$2) AS cc,
             a.status<>'pending' AS history,s.approver_name AS current_approver_name
         FROM approvals a LEFT JOIN approval_steps s ON s.approval_id=a.id AND s.status='pending'
         WHERE a.customer_id=$1 AND ($5::text IS NULL OR a.project_id=$5)
         AND ($6::text IS NULL OR strpos(lower(a.number||' '||a.title||' '||a.applicant_name),lower($6))>0)
         AND {VISIBLE_SQL} ORDER BY a.created_at DESC,a.number DESC");
    let rows: Vec<ApprovalListRow> = sqlx::query_as(&sql)
        .bind(customer)
        .bind(&actor.id)
        .bind(sees_customer_records(&actor))
        .bind(actor.has("projects"))
        .bind(query.project_id)
        .bind(query.search)
        .fetch_all(&state.pool)
        .await?;
    let mut counts = [0usize; 5];
    let mut matching = Vec::new();
    for row in rows {
        let flags = [row.pending, row.mine, row.processed, row.cc, row.history];
        for (count, flag) in counts.iter_mut().zip(flags) {
            *count += usize::from(flag);
        }
        let include = match query.view.as_deref() {
            Some("pending") => row.pending,
            Some("mine") => row.mine,
            Some("processed") => row.processed,
            Some("cc") => row.cc,
            Some("history") => row.history,
            _ => true,
        };
        if include {
            let mut item = row.approval.summary();
            item["currentApproverName"] = json!(row.current_approver_name);
            item["canDecide"] = json!(row.pending);
            matching.push(item);
        }
    }
    let total = matching.len();
    let page_size = query.page_size.unwrap_or(50).clamp(1, 100);
    let skip = query
        .page
        .unwrap_or(1)
        .saturating_sub(1)
        .saturating_mul(page_size);
    let items: Vec<_> = matching
        .into_iter()
        .skip(skip as usize)
        .take(page_size as usize)
        .collect();
    Ok(Json(
        json!({"items":items,"total":total,"counts":{"pending":counts[0],"mine":counts[1],"processed":counts[2],"cc":counts[3],"history":counts[4]}}),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Decision {
    action: String,
    #[serde(default)]
    comment: String,
    step_id: Option<String>,
}

async fn pending_step(
    connection: &mut PgConnection,
    approval_id: &str,
) -> Result<Option<Step>, ApiError> {
    Ok(sqlx::query_as("SELECT s.*,u.active FROM approval_steps s JOIN users u ON u.id=s.approver_id WHERE s.approval_id=$1 AND s.status='pending'")
        .bind(approval_id).fetch_optional(connection).await?)
}

async fn decide(
    State(state): State<AppState>,
    Path((customer, approval_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(input): Json<Decision>,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let approval = visible_approval(&state.pool, &actor, &approval_id).await?;
    if !matches!(input.action.as_str(), "approve" | "reject") {
        return Err(ApiError::bad("请选择同意或驳回"));
    }
    if input.comment.chars().count() > 2000 || input.comment.contains('\0') {
        return Err(ApiError::bad("处理意见最多 2000 个字符"));
    }
    let mut tx = state.pool.begin().await?;
    let expected = match input.step_id {
        Some(step_id) => step_id,
        None => {
            pending_step(&mut tx, &approval_id)
                .await?
                .ok_or_else(decided)?
                .node_id
        }
    };
    let active: bool = sqlx::query_scalar("SELECT active FROM users WHERE id=$1 FOR SHARE")
        .bind(&actor.id)
        .fetch_one(&mut *tx)
        .await?;
    if !active {
        return Err(ApiError::unauthorized());
    }
    let state_now: String = sqlx::query_scalar(
        "SELECT status FROM approvals WHERE customer_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(&customer)
    .bind(&approval_id)
    .fetch_one(&mut *tx)
    .await?;
    if state_now != "pending" {
        return Err(decided());
    }
    let current = pending_step(&mut tx, &approval_id)
        .await?
        .filter(|step| step.node_id == expected)
        .ok_or_else(decided)?;
    if !current.active || current.approver_id != actor.id {
        return Err(ApiError::forbidden());
    }
    let approve = input.action == "approve";
    sqlx::query("UPDATE approval_steps SET status=$3 WHERE approval_id=$1 AND position=$2")
        .bind(&approval_id)
        .bind(current.position)
        .bind(if approve { "approved" } else { "rejected" })
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO approval_history(approval_id,position,action,actor_id,actor_name,comment) VALUES($1,$2,$3,$4,$5,$6)")
        .bind(&approval_id).bind(current.position).bind(&input.action).bind(&actor.id).bind(&actor.name).bind(input.comment.trim())
        .execute(&mut *tx).await?;
    if !approve {
        sqlx::query(
            "UPDATE approval_steps SET status='skipped' WHERE approval_id=$1 AND status='waiting'",
        )
        .bind(&approval_id)
        .execute(&mut *tx)
        .await?;
    }
    let next: Option<String> = if approve {
        sqlx::query_scalar("UPDATE approval_steps SET status='pending' WHERE approval_id=$1 AND position=$2 AND status='waiting' RETURNING approver_id")
            .bind(&approval_id).bind(current.position+1).fetch_optional(&mut *tx).await?
    } else {
        None
    };
    if let Some(approver_id) = next {
        notifications::enqueue(
            &mut tx,
            &customer,
            &approver_id,
            Some((&approval_id, Some(current.position + 1))),
            "待处理审批",
            &approval.title,
        )
        .await?;
    } else {
        sqlx::query("UPDATE approvals SET status=$2 WHERE id=$1")
            .bind(&approval_id)
            .bind(if approve { "approved" } else { "rejected" })
            .execute(&mut *tx)
            .await?;
        notifications::enqueue(
            &mut tx,
            &customer,
            &approval.applicant_id,
            Some((&approval_id, None)),
            if approve {
                "审批已通过"
            } else {
                "审批已驳回"
            },
            &approval.title,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(approval_json(&state.pool, &actor, approval).await?))
}

fn decided() -> ApiError {
    ApiError::conflict("该审批节点已办理，请刷新详情")
}

async fn remind(
    State(state): State<AppState>,
    Path((customer, approval_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let approval = visible_approval(&state.pool, &actor, &approval_id).await?;
    if actor.id != approval.applicant_id && !sees_customer_records(&actor) {
        return Err(ApiError::forbidden());
    }
    let mut tx = state.pool.begin().await?;
    sqlx::query("SELECT id FROM approvals WHERE customer_id=$1 AND id=$2 FOR UPDATE")
        .bind(&customer)
        .bind(&approval_id)
        .execute(&mut *tx)
        .await?;
    let current = pending_step(&mut tx, &approval_id)
        .await?
        .filter(|step| step.active)
        .ok_or_else(|| ApiError::bad("当前没有可催办的办理人"))?;
    let sent: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM notifications WHERE approval_id=$1 AND position=$2 AND title='审批催办' AND created_at>now()-interval '5 minutes')",
    ).bind(&approval_id).bind(current.position).fetch_one(&mut *tx).await?;
    if !sent {
        notifications::enqueue(
            &mut tx,
            &customer,
            &current.approver_id,
            Some((&approval_id, Some(current.position))),
            "审批催办",
            &approval.title,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"ok":true})))
}

pub(crate) async fn seed_demo(state: &AppState) -> Result<(), ApiError> {
    let mut connection = state.pool.acquire().await?;
    for (applicant, name, flow, title, values, project, request) in [
        (
            "bj-zhouning",
            "周宁",
            "expense",
            "项目走访交通费用报销",
            json!({"amount":"420.00","details":"现场走访发生的市内交通费用，共三笔。"}),
            Some("p1"),
            "sample-expense",
        ),
        (
            "bj-zhouning",
            "周宁",
            "payment",
            "云栖数字化项目 · 服务费付款申请",
            json!({"amount":"100000.00","payee":"云栖科技","reason":"按约支付项目服务费。"}),
            Some("p1"),
            "sample-payment",
        ),
        (
            "bj-lucheng",
            "陆承",
            "expense",
            "资料整理费用报销",
            json!({"amount":"180.00","details":"项目沟通资料的印制费用。"}),
            None,
            "sample-expense-other",
        ),
    ] {
        let exists:bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM approvals WHERE customer_id='beijing' AND applicant_id=$1 AND request_id=$2)")
            .bind(applicant).bind(request).fetch_one(&mut *connection).await?;
        if exists {
            continue;
        }
        let version:Option<i32> = sqlx::query_scalar("SELECT version FROM flows WHERE customer_id='beijing' AND id=$1 AND enabled AND public")
            .bind(flow).fetch_optional(&mut *connection).await?;
        let Some(1) = version else {
            continue;
        };
        let actor = Actor {
            id: applicant.to_string(),
            name: name.to_string(),
            role: "employee".to_string(),
            customer_id: "beijing".to_string(),
            permissions: vec!["projects".to_string()],
            token_hash: String::new(),
        };
        let input = ApprovalInput {
            flow_id: flow.to_string(),
            version: 1,
            title: title.to_string(),
            values,
            project_id: project.map(str::to_owned),
            request_id: Some(request.to_string()),
            cc_ids: if request == "sample-expense-other" {
                vec!["bj-zhouning".to_string()]
            } else {
                Vec::new()
            },
        };
        // An administrator may have changed demo records since the first launch.
        if let Err(error) = submit_approval(state, &actor, input).await {
            tracing::warn!(%request,?error,"could not provision one demo approval");
        }
    }
    Ok(())
}

#[cfg(test)]
mod postgres_tests {
    use super::super::{AppState, api, app, auth, seed};
    use reqwest::{Client, StatusCode};
    use serde_json::{Value, json};
    use sqlx::postgres::PgPoolOptions;

    async fn demo(client: &Client, base: &str, username: &str) -> String {
        let profile: Value = client
            .post(format!("{base}/auth/demo"))
            .json(&json!({"username":username}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        profile["token"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    #[ignore = "requires an isolated PostgreSQL database in OAI_TEST_DATABASE_URL"]
    async fn duplicate_decision_keeps_one_history_entry_and_preserves_the_next_node() {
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
            otp_key: api::id(),
            dummy_password: auth::hash_password(api::id()).await.unwrap(),
        };
        seed::run(&state).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app(state)).await.unwrap() });
        let client = Client::new();
        let admin = demo(&client, &base, "admin").await;
        let applicant = demo(&client, &base, "bj.lucheng").await;
        let reviewer = demo(&client, &base, "bj.linyuan").await;
        let c = format!("{base}/customers/beijing");
        let node = |id| json!({"id":id,"type":"approval","label":"审阅","approverId":"bj-linyuan"});
        let flow: Value = client
            .post(format!("{c}/flows"))
            .bearer_auth(&admin)
            .json(&json!({
                "name":"并发审批验证","category":"日常业务","enabled":true,"public":true,
                "fields":[{"id":"title","type":"text","label":"申请标题","required":true}],
                "nodes":[node("step1"),node("step2")]
            }))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let cc = demo(&client, &base, "bj.zhouning").await;
        let submission = json!({"flowId":flow["id"],"version":flow["version"],"title":"并发验证", "values":{},"requestId":api::id(),"ccIds":["bj-zhouning","bj-zhouning"]});
        let mut invalid = submission.clone();
        invalid["ccIds"] = json!(["sh-admin"]);
        assert_eq!(
            client
                .post(format!("{c}/approvals"))
                .bearer_auth(&applicant)
                .json(&invalid)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::BAD_REQUEST
        );
        let submit = || {
            client
                .post(format!("{c}/approvals"))
                .bearer_auth(&applicant)
                .json(&submission)
                .send()
        };
        let (first, second) = tokio::join!(submit(), submit());
        let first: Value = first
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let second: Value = second
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(first["id"], second["id"]);
        let approval = first["id"].as_str().unwrap();
        let copied: Value = client
            .get(format!("{c}/approvals?view=cc"))
            .bearer_auth(&cc)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let matching = copied["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["id"] == approval)
            .count();
        assert_eq!(matching, 1);
        let recipient_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM approval_cc WHERE approval_id=$1")
                .bind(approval)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(recipient_count, 1);

        let decide = || {
            client
                .post(format!("{c}/approvals/{approval}/decision"))
                .bearer_auth(&reviewer)
                .json(&json!({"action":"approve","comment":"已核对","stepId":"step1"}))
                .send()
        };
        let (first, second) = tokio::join!(decide(), decide());
        let statuses = [first.unwrap().status(), second.unwrap().status()];
        assert!(statuses.contains(&StatusCode::OK));
        assert!(statuses.contains(&StatusCode::CONFLICT));
        let detail: Value = client
            .get(format!("{c}/approvals/{approval}"))
            .bearer_auth(&reviewer)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(detail["currentStepId"], "step2");
        assert_eq!(detail["status"], "pending");
        assert_eq!(detail["history"].as_array().unwrap().len(), 2);
        server.abort();
    }
}
