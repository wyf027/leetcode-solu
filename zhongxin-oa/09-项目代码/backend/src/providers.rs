use std::{env, sync::OnceLock, time::Duration};

use chrono::{SecondsFormat, Utc};
use hmac::{Hmac, Mac};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Sha256;
use tokio::sync::Mutex;

const SMS_HOST: &str = "smsv3.bj.baidubce.com";
const SMS_PATH: &str = "/api/v3/sendSms";
const GOOGLE_TOKEN: &str = "https://oauth2.googleapis.com/token";
const FCM_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";

fn setting(key: &str) -> Option<String> {
    env::var(key).ok().filter(|value| !value.trim().is_empty())
}

fn http() -> Result<&'static Client, String> {
    static HTTP: OnceLock<Result<Client, String>> = OnceLock::new();
    HTTP.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|_| "无法初始化供应商客户端".to_owned())
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn signature(secret: &[u8], message: &str) -> String {
    // HMAC-SHA256 accepts arbitrary key lengths.
    let mut signer = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts any key length");
    signer.update(message.as_bytes());
    signer
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn canonical_header(value: &str) -> String {
    value
        .trim()
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn sms_authorization(ak: &str, sk: &str, date: &str) -> String {
    let prefix = format!("bce-auth-v1/{ak}/{date}/300");
    let key = signature(sk.as_bytes(), &prefix);
    let request = format!(
        "POST\n{SMS_PATH}\n\nhost:{SMS_HOST}\nx-bce-date:{}",
        canonical_header(date)
    );
    let signed = signature(key.as_bytes(), &request);
    format!("{prefix}/host;x-bce-date/{signed}")
}

pub(crate) fn sms_configured() -> bool {
    [
        "OAI_BAIDU_SMS_AK",
        "OAI_BAIDU_SMS_SK",
        "OAI_BAIDU_SMS_TEMPLATE",
        "OAI_BAIDU_SMS_SIGNATURE",
    ]
    .iter()
    .all(|key| setting(key).is_some())
}

pub(crate) async fn send_sms(phone: &str, code: &str) -> Result<(), String> {
    let (Some(ak), Some(sk), Some(template), Some(signature_id)) = (
        setting("OAI_BAIDU_SMS_AK"),
        setting("OAI_BAIDU_SMS_SK"),
        setting("OAI_BAIDU_SMS_TEMPLATE"),
        setting("OAI_BAIDU_SMS_SIGNATURE"),
    ) else {
        return Err("短信通道尚未配置".into());
    };

    let date = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let field = setting("OAI_BAIDU_SMS_CODE_FIELD").unwrap_or_else(|| "code".into());
    let mut variables = serde_json::Map::new();
    variables.insert(field, json!(code));
    if let Some(ttl_field) = setting("OAI_BAIDU_SMS_TTL_FIELD") {
        variables.insert(ttl_field, json!("5"));
    }
    let response = http()?.post(format!("https://{SMS_HOST}{SMS_PATH}"))
        .header("authorization",sms_authorization(&ak,&sk,&date))
        .header("x-bce-date",&date)
        .json(&json!({"mobile":phone,"template":template,"signatureId":signature_id,"contentVar":variables}))
        .send().await.map_err(|_| "短信通道连接失败".to_owned())?;
    if !response.status().is_success() {
        return Err(format!("短信通道 HTTP {}", response.status().as_u16()));
    }
    let body: Value = response
        .json()
        .await
        .map_err(|_| "短信通道返回了无效响应".to_owned())?;
    let successful = |v: &Value| v.as_str() == Some("1000") || v.as_u64() == Some(1000);
    if !successful(&body["code"])
        || !body["data"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| successful(&row["code"])))
    {
        return Err("短信平台未受理请求，请检查签名和模板".into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    client_email: String,
    private_key: String,
}

#[derive(Serialize)]
struct GoogleAssertion<'a> {
    iss: &'a str,
    scope: &'static str,
    aud: &'static str,
    iat: i64,
    exp: i64,
}

#[derive(Deserialize)]
struct OAuthToken {
    access_token: String,
    expires_in: i64,
}

struct FirebaseToken {
    project: String,
    access: String,
    expires_at: i64,
}

pub(crate) fn push_configured() -> bool {
    setting("OAI_FCM_SERVICE_ACCOUNT_FILE").is_some()
}

async fn firebase_access() -> Result<(String, String), String> {
    static TOKEN: OnceLock<Mutex<Option<FirebaseToken>>> = OnceLock::new();
    let mut saved = TOKEN.get_or_init(|| Mutex::new(None)).lock().await;
    let now = Utc::now().timestamp();
    if let Some(token) = saved.as_ref().filter(|token| token.expires_at > now + 30) {
        return Ok((token.project.clone(), token.access.clone()));
    }
    let path =
        setting("OAI_FCM_SERVICE_ACCOUNT_FILE").ok_or_else(|| "移动推送通道尚未配置".to_owned())?;
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|_| "无法读取推送凭据".to_owned())?;
    let creds: ServiceAccount =
        serde_json::from_slice(&bytes).map_err(|_| "推送凭据格式无效".to_owned())?;
    if creds.project_id.is_empty()
        || !creds
            .project_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("推送项目标识无效".into());
    }
    let key = EncodingKey::from_rsa_pem(creds.private_key.as_bytes())
        .map_err(|_| "推送私钥格式无效".to_owned())?;
    let assertion = jsonwebtoken::encode(
        &Header::new(Algorithm::RS256),
        &GoogleAssertion {
            iss: &creds.client_email,
            scope: FCM_SCOPE,
            aud: GOOGLE_TOKEN,
            iat: now,
            exp: now + 3600,
        },
        &key,
    )
    .map_err(|_| "无法生成推送授权".to_owned())?;
    let response = http()?
        .post(GOOGLE_TOKEN)
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", assertion.as_str()),
        ])
        .send()
        .await
        .map_err(|_| "推送授权服务连接失败".to_owned())?;
    if !response.status().is_success() {
        return Err(format!("推送授权 HTTP {}", response.status().as_u16()));
    }
    let oauth: OAuthToken = response
        .json()
        .await
        .map_err(|_| "推送授权响应无效".to_owned())?;
    let pair = (creds.project_id.clone(), oauth.access_token.clone());
    *saved = Some(FirebaseToken {
        project: creds.project_id,
        access: oauth.access_token,
        expires_at: now + oauth.expires_in.clamp(0, 3600),
    });
    Ok(pair)
}

pub(crate) async fn send_push(
    token: &str,
    platform: &str,
    title: &str,
    body: &str,
    approval_id: Option<&str>,
) -> Result<(), String> {
    let (project, access) = firebase_access().await?;
    let mut message = json!({"token":token,"notification":{"title":title,"body":body}});
    if let Some(id) = approval_id {
        message["data"] = json!({"approvalId":id});
    }
    if platform == "android" {
        message["android"] = json!({"priority":"HIGH"});
    } else if platform == "ios" {
        message["apns"] = json!({"headers":{"apns-push-type":"alert","apns-priority":"10"},"payload":{"aps":{"sound":"default"}}});
    }
    let response = http()?
        .post(format!(
            "https://fcm.googleapis.com/v1/projects/{project}/messages:send"
        ))
        .bearer_auth(access)
        .json(&json!({"message":message}))
        .send()
        .await
        .map_err(|_| "移动推送通道连接失败".to_owned())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("移动推送 HTTP {}", response.status().as_u16()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bce_signing_key_matches_documented_example() {
        let keys = signature(
            b"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "bce-auth-v1/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/2015-04-27T08:23:49Z/1800",
        );
        assert_eq!(
            keys,
            "1d5ce5f464064cbee060330d973218821825ac6952368a482a592e6615aef479"
        );
        assert_eq!(
            canonical_header("2015-04-27T08:23:49Z"),
            "2015-04-27T08%3A23%3A49Z"
        );
    }
}
