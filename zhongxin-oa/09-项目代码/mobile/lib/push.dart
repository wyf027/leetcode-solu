import 'dart:async';

import 'package:firebase_core/firebase_core.dart';
import 'package:firebase_messaging/firebase_messaging.dart';
import 'package:flutter/foundation.dart';

class MobilePush {
  final _opened = StreamController<Map<String, dynamic>>.broadcast();
  final _arrived = StreamController<void>.broadcast();
  final _tokens = StreamController<String>.broadcast();
  StreamSubscription<RemoteMessage>? _openSubscription;
  StreamSubscription<RemoteMessage>? _messageSubscription;
  StreamSubscription<String>? _tokenSubscription;
  Future<void>? _startup;
  FirebaseMessaging? _messaging;
  bool _disposed = false;
  bool _authorized = false;
  String? get platform => switch (defaultTargetPlatform) {
    TargetPlatform.iOS when !kIsWeb => 'ios',
    TargetPlatform.android when !kIsWeb => 'android',
    _ => null,
  };
  Stream<Map<String, dynamic>> get opened => _opened.stream;
  Stream<void> get arrived => _arrived.stream;
  Stream<String> get tokens => _tokens.stream;

  Future<void> start() => _startup ??= _initialize();

  Future<void> _initialize() async {
    if (platform == null) return;
    const apiKey = String.fromEnvironment('OAI_FIREBASE_API_KEY');
    const appId = String.fromEnvironment('OAI_FIREBASE_APP_ID');
    const projectId = String.fromEnvironment('OAI_FIREBASE_PROJECT_ID');
    const senderId = String.fromEnvironment('OAI_FIREBASE_SENDER_ID');
    try {
      await Firebase.initializeApp(
        options:
            [
              apiKey,
              appId,
              projectId,
              senderId,
            ].every((value) => value.isNotEmpty)
            ? const FirebaseOptions(
                apiKey: apiKey,
                appId: appId,
                projectId: projectId,
                messagingSenderId: senderId,
              )
            : null,
      );
      if (_disposed) return;
      final messaging = FirebaseMessaging.instance;
      _messaging = messaging;
      _openSubscription = FirebaseMessaging.onMessageOpenedApp.listen(
        (message) => _opened.add(message.data),
      );
      _messageSubscription = FirebaseMessaging.onMessage.listen(
        (_) => _arrived.add(null),
      );
      _tokenSubscription = messaging.onTokenRefresh.listen(
        (token) => _tokens.add(token),
      );
      final initial = await messaging.getInitialMessage();
      if (!_disposed && initial != null) _opened.add(initial.data);
    } catch (_) {
      // Preview installations can operate without a Firebase project.
    }
  }

  Future<String?> token() async {
    await start();
    final messaging = _messaging;
    if (messaging == null || _disposed) return null;
    try {
      if (!_authorized) {
        final permission = await messaging.requestPermission();
        _authorized =
            permission.authorizationStatus == AuthorizationStatus.authorized ||
            permission.authorizationStatus == AuthorizationStatus.provisional;
      }
      if (!_authorized) return null;
      await messaging.setAutoInitEnabled(true);
      if (platform == 'ios') {
        await messaging.setForegroundNotificationPresentationOptions(
          alert: true,
          badge: true,
          sound: true,
        );
        // APNs registration can finish after the permission dialog closes.
        for (var attempt = 0; attempt < 10; attempt++) {
          if (_disposed) return null;
          if (await messaging.getAPNSToken() != null) break;
          await Future<void>.delayed(const Duration(seconds: 1));
        }
        if (await messaging.getAPNSToken() == null) return null;
      }
      return await messaging.getToken();
    } catch (_) {
      return null;
    }
  }

  Future<void> clearToken() async {
    try {
      await _messaging?.setAutoInitEnabled(false);
      await _messaging?.deleteToken();
    } catch (_) {
      // A failed push operation must leave sign-out available.
    }
  }

  void dispose() {
    _disposed = true;
    _openSubscription?.cancel();
    _messageSubscription?.cancel();
    _tokenSubscription?.cancel();
    _opened.close();
    _arrived.close();
    _tokens.close();
  }
}
