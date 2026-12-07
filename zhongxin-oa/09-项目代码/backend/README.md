# 中信 OA 一期 Rust 服务

Rust、Axum、SQLx 和 PostgreSQL。Web 与 Flutter 共用 `/api/v1`，Web 通过同源 Cookie，Flutter 原生通过 Bearer 会话。服务启动后执行数据库迁移，文件保存在独立目录。

## 启动

设置 `DATABASE_URL`、`OAI_UPLOADS`、`OAI_BIND`、`OAI_WEB_ORIGIN` 和 `OAI_OTP_KEY`。用 `cargo run --locked` 启动，`GET /api/v1/health` 验证连接 PostgreSQL。接口摘要在 `GET /api/v1/docs`。

首次正式启动通过 `OAI_ADMIN_USERNAME`、`OAI_ADMIN_PHONE` 和 `OAI_ADMIN_PASSWORD` 创建管理员。生产入口使用 HTTPS。备份时同时保存数据库和上传目录。

`OAI_DEMO=1` 仅用于独立预览库，会创建演示账号和业务样本。预览登录页可选择演示身份。可选 `OAI_DEMO_PASSWORD` 给预览账号配置统一的测试密码。

## 外部通道

- 百度智能云短信配置 `OAI_BAIDU_SMS_AK`、`OAI_BAIDU_SMS_SK`、`OAI_BAIDU_SMS_SIGNATURE` 和 `OAI_BAIDU_SMS_TEMPLATE`。验证码变量默认 `code`，可用 `OAI_BAIDU_SMS_CODE_FIELD` 改名。如模板有有效期变量，使用 `OAI_BAIDU_SMS_TTL_FIELD`。
- 移动推送通过 `OAI_FCM_SERVICE_ACCOUNT_FILE` 加载 Firebase 服务账号。Flutter 原生客户端使用同一 Firebase 项目。iOS 的 APNs 配置在 Firebase 项目中完成。消息仍保存在库中，供站内通知读取。

## 验证

`cargo test --locked` 执行单元测试。使用隔离的演示数据库启动服务后，可执行下列联调，用例会在该库中创建测试记录。

```sh
python3 tests/preview_smoke.py http://127.0.0.1:18977
```

在 server20，预览代理把 `/api/` 转发给 Rust，把 `/mobile/` 指向 Flutter Web 构建，其余路由转发给 Next.js。代理位于 `../web/scripts/preview-gateway.mjs`。
