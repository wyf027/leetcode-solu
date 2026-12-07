import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:http/http.dart' as http;

import 'model.dart';

class ApiError implements Exception {
  ApiError(this.message, {this.status});
  final String message;
  final int? status;
  @override
  String toString() => message;
}

class Download {
  const Download(this.bytes, this.name, this.type);
  final Uint8List bytes;
  final String name;
  final String type;
}

class OaiApi {
  OaiApi({http.Client? client, Uri? origin})
    : _client = client ?? http.Client(),
      _origin =
          origin ??
          (kIsWeb && _configuredOrigin.isEmpty
              ? Uri.base.replace(path: '')
              : Uri.parse(_configuredOrigin));

  static const _configuredOrigin = String.fromEnvironment('OAI_API_ORIGIN');
  static const _secure = FlutterSecureStorage();
  static const _tokenKey = 'oai.session';
  final http.Client _client;
  final Uri _origin;
  String? _token;

  Future<void> restore() async {
    if (!kIsWeb) _token = await _secure.read(key: _tokenKey);
  }

  Future<void> _saveToken(String? token) async {
    if (kIsWeb) return;
    _token = token;
    if (token == null) {
      await _secure.delete(key: _tokenKey);
    } else {
      await _secure.write(key: _tokenKey, value: token);
    }
  }

  Uri uri(String path, [Map<String, String>? query]) {
    if (!_origin.hasScheme) {
      throw ApiError('应用尚未配置审批服务地址');
    }
    final prefix = _origin.path.replaceFirst(RegExp(r'/+$'), '');
    return _origin
        .resolve('/')
        .replace(path: '$prefix/api/v1$path', queryParameters: query);
  }

  String customer(String id, String path) =>
      '/customers/${Uri.encodeComponent(id)}$path';

  Map<String, String> get _headers => {
    if (_token != null) 'Authorization': 'Bearer $_token',
  };

  ApiError _error(http.Response response) {
    try {
      final body = object(jsonDecode(utf8.decode(response.bodyBytes)));
      final message = text(body['error']);
      if (message.isNotEmpty) {
        return ApiError(message, status: response.statusCode);
      }
    } on FormatException {
      // A non-JSON proxy error has no API error string.
    }
    return ApiError(switch (response.statusCode) {
      401 => '请重新登录',
      403 => '当前账号无权执行此操作',
      404 => '该记录暂不可用',
      _ => '请求失败（${response.statusCode}），请重试',
    }, status: response.statusCode);
  }

  void _check(http.Response response) {
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw _error(response);
    }
  }

  Future<Json> request(
    String method,
    String path, {
    Json? data,
    Map<String, String>? query,
  }) async {
    try {
      final request = http.Request(method, uri(path, query));
      request.headers.addAll(_headers);
      request.headers['Accept'] = 'application/json';
      if (data != null) {
        request.headers['Content-Type'] = 'application/json';
        request.bodyBytes = utf8.encode(jsonEncode(data));
      }
      final response = await _client
          .send(request)
          .then(http.Response.fromStream)
          .timeout(const Duration(seconds: 30));
      _check(response);
      if (response.bodyBytes.isEmpty) return {};
      return object(jsonDecode(utf8.decode(response.bodyBytes)));
    } on http.ClientException {
      throw ApiError('无法连接审批服务，请检查网络后重试');
    } on FormatException {
      throw ApiError('审批服务响应格式异常，请稍后重试');
    }
  }

  Future<Json> get(String path, {Map<String, String>? query}) =>
      request('GET', path, query: query);

  Future<Json> post(String path, [Json data = const {}]) =>
      request('POST', path, data: data);

  Future<Json> login(String path, Json credentials) async {
    final payload = await post('/auth/$path', credentials);
    if (!kIsWeb) {
      final token = text(payload['token']);
      if (token.isEmpty) throw ApiError('登录服务未返回会话凭据');
      await _saveToken(token);
    }
    return payload;
  }

  Future<void> clearLocalSession() => _saveToken(null);

  Future<void> logout() async {
    try {
      await post('/auth/logout');
    } on ApiError catch (error) {
      if (error.status != 401) rethrow;
    }
    await _saveToken(null);
  }

  Future<Json> upload(String id, String name, Uint8List bytes) async {
    final request = http.MultipartRequest('POST', uri(customer(id, '/files')));
    request.headers.addAll(_headers);
    request.files.add(
      http.MultipartFile.fromBytes('file', bytes, filename: name),
    );
    try {
      final response = await _client
          .send(request)
          .then(http.Response.fromStream)
          .timeout(const Duration(seconds: 45));
      _check(response);
      return object(jsonDecode(utf8.decode(response.bodyBytes)));
    } on http.ClientException {
      throw ApiError('无法上传附件，请检查网络后重试');
    }
  }

  Future<Download> download(String customerId, String id) async {
    final path = customer(customerId, '/files/${Uri.encodeComponent(id)}');
    final response = await _client
        .get(uri(path), headers: _headers)
        .timeout(const Duration(seconds: 30));
    _check(response);
    final disposition = response.headers['content-disposition'] ?? '';
    final encoded = RegExp(
      r"filename\*=UTF-8''([^;]+)",
      caseSensitive: false,
    ).firstMatch(disposition)?.group(1);
    final fallback = RegExp(
      r'filename="?([^";]+)',
      caseSensitive: false,
    ).firstMatch(disposition)?.group(1);
    String name = fallback ?? '附件';
    if (encoded != null) {
      try {
        name = Uri.decodeComponent(encoded);
      } on FormatException {
        // Use the fallback filename when an older server sends invalid encoding.
      }
    }
    return Download(
      response.bodyBytes,
      name,
      response.headers['content-type'] ?? '',
    );
  }
}
