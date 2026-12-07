use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use sqlx::FromRow;

use crate::{
    AppState,
    api::{ApiError, ApiResult, id, required},
    auth::scope,
    business, workflow,
};

const FILE_MAX: usize = 10 * 1024 * 1024;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/customers/{customer}/files",
            post(upload).layer(DefaultBodyLimit::max(FILE_MAX + 64 * 1024)),
        )
        .route("/customers/{customer}/files/{file}", get(download))
}

fn type_from_bytes(bytes: &[u8], name: &str) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some("application/zip")
    } else if name.ends_with(".txt") && !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok() {
        Some("text/plain")
    } else if name.ends_with(".csv") && !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok() {
        Some("text/csv")
    } else {
        None
    }
}

async fn upload(
    State(state): State<AppState>,
    Path(customer): Path<String>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult {
    let actor = scope(&state, &headers, &customer).await?;
    let mut file = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::bad("文件上传格式无效或超出大小限制"))?
    {
        if field.name() != Some("file") {
            continue;
        }
        if file.is_some() {
            return Err(ApiError::bad("每次只可上传一个文件"));
        }
        let raw_name = field.file_name().unwrap_or("附件");
        let name = required(
            raw_name.rsplit(['/', '\\']).next().unwrap_or("附件"),
            "文件名",
            240,
        )?;
        let bytes = field
            .bytes()
            .await
            .map_err(|_| ApiError::bad("文件不得超过 10 MB"))?;
        if bytes.is_empty() || bytes.len() > FILE_MAX {
            return Err(ApiError::bad("文件不能为空，且不得超过 10 MB"));
        }
        let mime = type_from_bytes(&bytes, &name.to_ascii_lowercase())
            .ok_or_else(|| ApiError::bad("请选择 JPG、PNG、PDF、ZIP、TXT 或 CSV 文件"))?;
        file = Some((name, mime, bytes));
    }
    let (name, mime, bytes) = file.ok_or_else(|| ApiError::bad("请选择附件"))?;
    let file_id = id();
    let path = state.uploads.join(&file_id);
    tokio::fs::write(&path, &bytes)
        .await
        .map_err(|_| ApiError::internal())?;
    let result = sqlx::query("INSERT INTO attachments(id,customer_id,owner_id,name,content_type,size) VALUES($1,$2,$3,$4,$5,$6)")
        .bind(&file_id).bind(&customer).bind(&actor.id).bind(&name).bind(mime).bind(bytes.len() as i64)
        .execute(&state.pool).await;
    if let Err(error) = result {
        let _ = tokio::fs::remove_file(path).await;
        return Err(error.into());
    }
    Ok(Json(
        json!({"id":file_id,"name":name,"contentType":mime,"size":bytes.len(),
        "url":format!("/api/v1/customers/{customer}/files/{file_id}")}),
    ))
}

#[derive(FromRow)]
struct File {
    owner_id: String,
    name: String,
    content_type: String,
}

async fn download(
    State(state): State<AppState>,
    Path((customer, file_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let actor = scope(&state, &headers, &customer).await?;
    let file: File = sqlx::query_as(
        "SELECT owner_id,name,content_type FROM attachments WHERE customer_id=$1 AND id=$2",
    )
    .bind(&customer)
    .bind(&file_id)
    .fetch_one(&state.pool)
    .await?;
    if file.owner_id != actor.id
        && !workflow::can_download(&state.pool, &actor, &file_id).await?
        && !business::can_download(&state.pool, &actor, &file_id).await?
    {
        return Err(ApiError::not_found());
    }
    let bytes = tokio::fs::read(state.uploads.join(&file_id))
        .await
        .map_err(|_| ApiError::not_found())?;
    let disposition = if file.content_type.starts_with("image/") {
        "inline"
    } else {
        "attachment"
    };
    let encoded: String = file
        .name
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_') {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    let content_type =
        HeaderValue::from_str(&file.content_type).map_err(|_| ApiError::internal())?;
    let disposition = HeaderValue::from_str(&format!("{disposition}; filename*=UTF-8''{encoded}"))
        .map_err(|_| ApiError::internal())?;
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, disposition),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            ),
        ],
        bytes,
    )
        .into_response())
}
