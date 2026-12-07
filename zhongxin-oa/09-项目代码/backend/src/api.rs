use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

pub(crate) type ApiResult = Result<Json<Value>, ApiError>;

#[derive(Debug)]
pub(crate) struct ApiError(StatusCode, String);

impl ApiError {
    pub(crate) fn bad(message: impl Into<String>) -> Self {
        Self(StatusCode::BAD_REQUEST, message.into())
    }

    pub(crate) fn forbidden() -> Self {
        Self(StatusCode::FORBIDDEN, "当前账号无权执行此操作".into())
    }

    pub(crate) fn not_found() -> Self {
        Self(StatusCode::NOT_FOUND, "记录不存在或当前账号不可访问".into())
    }

    pub(crate) fn unauthorized() -> Self {
        Self(StatusCode::UNAUTHORIZED, "请重新登录".into())
    }

    pub(crate) fn conflict(message: impl Into<String>) -> Self {
        Self(StatusCode::CONFLICT, message.into())
    }

    pub(crate) fn limited() -> Self {
        Self(
            StatusCode::TOO_MANY_REQUESTS,
            "尝试次数过多，请稍后重试".into(),
        )
    }

    pub(crate) fn unavailable(message: impl Into<String>) -> Self {
        Self(StatusCode::SERVICE_UNAVAILABLE, message.into())
    }

    pub(crate) fn internal() -> Self {
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "服务暂时无法处理该请求".into(),
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        if matches!(error, sqlx::Error::RowNotFound) {
            return Self::not_found();
        }
        if let Some(db) = error.as_database_error() {
            if db.is_unique_violation() {
                return Self::conflict(match db.constraint() {
                    Some("users_username_key") => "用户名已被使用",
                    Some("users_phone_key") => "手机号已被使用",
                    _ => "该记录已经存在",
                });
            }
            if db.is_foreign_key_violation() {
                return Self::bad("关联记录不存在");
            }
        }
        tracing::error!(kind=?error.as_database_error().and_then(|err| err.code()), "database operation failed");
        Self::internal()
    }
}

pub(crate) fn required(value: &str, label: &str, max_chars: usize) -> Result<String, ApiError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max_chars || value.contains('\0') {
        return Err(ApiError::bad(format!(
            "{label}不能为空，且最多 {max_chars} 个字符"
        )));
    }
    Ok(value.to_owned())
}

pub(crate) fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
