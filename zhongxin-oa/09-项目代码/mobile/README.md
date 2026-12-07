# 中信 OA 移动端

使用 Flutter 3.50 或更新版本构建。一期 Flutter 源码与 Web 管理端共用 Rust API。浏览器预览使用同源会话，原生应用使用存于系统安全存储中的 Bearer 会话。

## 浏览器预览

```sh
flutter pub get
flutter analyze
flutter test
flutter build web --release --base-href /mobile/ --no-web-resources-cdn
```

在管理端同源的 `/mobile/` 路径部署 `build/web/`，并把 `/api/v1/` 代理到 Rust 服务。演示身份与锁屏通知预览在 API 开放演示账号后出现。

## iPhone 与 Android

Android 发布构建使用 JDK 21 运行 Gradle 和发布检查，应用的 JVM 编译目标为 17。

原生构建指定 API 的 HTTPS 站点地址，例如 `flutter build apk --dart-define=OAI_API_ORIGIN=https://oa.example.com`。如果反向代理使用路径前缀，将前缀一并写入，例如 `https://oa.example.com/oai`。iPhone 构建应在装有 Xcode 和签名配置的 macOS 上进行。

设备推送使用 Firebase Cloud Messaging。分别注册 Android 应用 `cn.oai.oai_mobile` 和 iOS 应用 `cn.oai.oaiMobile`，并为原生冷启动配置平台文件。

- Android 将 `google-services.json` 放入 `android/app/`，工程会加载 Google Services Gradle 插件。
- iPhone 在 Xcode 中将 `GoogleService-Info.plist` 加入 Runner target。启用 Push Notifications 能力并选择匹配的签名描述文件。在 Firebase 项目配置 APNs。

Dart 初始化也可读取以下公开构建参数。

- `OAI_FIREBASE_API_KEY`
- `OAI_FIREBASE_APP_ID`
- `OAI_FIREBASE_PROJECT_ID`
- `OAI_FIREBASE_SENDER_ID`

Rust 服务使用同一 Firebase 项目的服务账号发送推送。 [Firebase Flutter 配置](https://firebase.google.com/docs/flutter/setup) 和 [Flutter 推送设备配置](https://firebase.google.com/docs/cloud-messaging/flutter/get-started)。

手机在登录后申请通知权限并绑定设备。系统通知打开后由 API 校验审批查看权限。浏览器锁屏预览和应用内消息使用普通 API，原生构建在缺少 Firebase 项目时也可继续登录和办理审批。
