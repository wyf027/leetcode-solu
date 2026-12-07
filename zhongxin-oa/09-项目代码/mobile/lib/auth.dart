import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import 'api.dart';
import 'model.dart' as model;
import 'ui.dart';

class LoginPage extends StatefulWidget {
  const LoginPage({
    super.key,
    required this.api,
    required this.onLogin,
    required this.changeRequired,
  });
  final OaiApi api;
  final Future<void> Function(model.Json) onLogin;
  final bool changeRequired;

  @override
  State<LoginPage> createState() => _LoginPageState();
}

class _LoginPageState extends State<LoginPage> {
  final _form = GlobalKey<FormState>();
  final _username = TextEditingController();
  final _password = TextEditingController();
  final _confirmation = TextEditingController();
  final _phone = TextEditingController();
  final _code = TextEditingController();
  bool _sms = false;
  bool _busy = false;
  bool _sending = false;
  bool _obscure = true;
  String? _error;
  String? _smsMessage;
  int _cooldown = 0;
  Timer? _timer;

  @override
  void dispose() {
    _timer?.cancel();
    _username.dispose();
    _password.dispose();
    _confirmation.dispose();
    _phone.dispose();
    _code.dispose();
    super.dispose();
  }

  bool _validPhone(String phone) {
    final compact = phone.replaceAll(RegExp(r'[ ()-]'), '');
    return RegExp(r'^1\d{10}$|^\+\d{8,15}$|^00861\d{10}$').hasMatch(compact);
  }

  Future<void> _sendCode() async {
    final phone = _phone.text.trim();
    if (!_validPhone(phone)) {
      setState(() => _error = '请输入有效手机号');
      return;
    }
    setState(() {
      _sending = true;
      _error = null;
      _smsMessage = null;
    });
    try {
      final response = await widget.api.post('/auth/sms/challenges', {
        'phone': phone,
      });
      if (!mounted) return;
      final previewCode = model.text(
        response['demoCode'] ?? response['previewCode'],
      );
      setState(() {
        _smsMessage = previewCode.isEmpty
            ? '验证码已发送，5 分钟内有效'
            : '演示验证码 $previewCode，5 分钟内有效';
        _cooldown = 60;
      });
      _timer?.cancel();
      _timer = Timer.periodic(const Duration(seconds: 1), (timer) {
        if (!mounted || _cooldown <= 1) timer.cancel();
        if (mounted) setState(() => _cooldown--);
      });
    } catch (error) {
      if (mounted) setState(() => _error = errorMessage(error));
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _submit() async {
    if (_busy || !_form.currentState!.validate()) return;
    FocusScope.of(context).unfocus();
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      model.Json account;
      if (widget.changeRequired) {
        await widget.api.post('/auth/change-password', {
          'password': _password.text,
        });
        account = await widget.api.get('/me');
      } else if (_sms) {
        account = await widget.api.login('sms/verify', {
          'phone': _phone.text.trim(),
          'code': _code.text.trim(),
        });
      } else {
        account = await widget.api.login('password', {
          'username': _username.text.trim(),
          'password': _password.text,
        });
      }
      if (mounted) await widget.onLogin(account);
    } catch (error) {
      if (mounted) setState(() => _error = errorMessage(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  InputDecoration _passwordDecoration(String label) => InputDecoration(
    labelText: label,
    suffixIcon: IconButton(
      tooltip: _obscure ? '显示密码' : '隐藏密码',
      onPressed: () => setState(() => _obscure = !_obscure),
      icon: Icon(
        _obscure ? Icons.visibility_outlined : Icons.visibility_off_outlined,
        size: 19,
      ),
    ),
  );

  @override
  Widget build(BuildContext context) => pageList([
    const SizedBox(height: 28),
    const Row(
      children: [
        OaiMark(size: 45),
        SizedBox(width: 11),
        Text(
          '中信 OA',
          style: TextStyle(
            color: darkRed,
            fontSize: 20,
            fontWeight: FontWeight.w800,
            letterSpacing: .6,
          ),
        ),
      ],
    ),
    const SizedBox(height: 32),
    Text(
      widget.changeRequired ? '设置新密码' : '欢迎登录',
      style: const TextStyle(fontSize: 27, fontWeight: FontWeight.w800),
    ),
    const SizedBox(height: 5),
    Text(
      widget.changeRequired ? '首次登录需设置新密码。' : '登录您的账号，进入移动工作台。',
      style: const TextStyle(color: muted),
    ),
    if (!widget.changeRequired) ...[
      const SizedBox(height: 20),
      SegmentedButton<bool>(
        showSelectedIcon: false,
        segments: const [
          ButtonSegment(value: false, label: Text('密码登录')),
          ButtonSegment(value: true, label: Text('验证码登录')),
        ],
        selected: {_sms},
        onSelectionChanged: _busy || _sending
            ? null
            : (values) => setState(() {
                _sms = values.first;
                _error = null;
              }),
      ),
    ],
    const SizedBox(height: 18),
    AutofillGroup(
      child: Form(
        key: _form,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (_sms && !widget.changeRequired) ...[
              TextFormField(
                controller: _phone,
                keyboardType: TextInputType.phone,
                autofillHints: const [AutofillHints.telephoneNumber],
                inputFormatters: [LengthLimitingTextInputFormatter(24)],
                decoration: const InputDecoration(labelText: '手机号'),
                validator: (value) =>
                    _validPhone(value ?? '') ? null : '请输入有效手机号',
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  Expanded(
                    child: TextFormField(
                      controller: _code,
                      keyboardType: TextInputType.number,
                      autofillHints: const [AutofillHints.oneTimeCode],
                      inputFormatters: [
                        FilteringTextInputFormatter.digitsOnly,
                        LengthLimitingTextInputFormatter(6),
                      ],
                      decoration: const InputDecoration(labelText: '验证码'),
                      validator: (value) =>
                          (value?.length ?? 0) == 6 ? null : '请输入 6 位验证码',
                      onFieldSubmitted: (_) => _submit(),
                    ),
                  ),
                  const SizedBox(width: 8),
                  OutlinedButton(
                    onPressed: _busy || _sending || _cooldown > 0
                        ? null
                        : _sendCode,
                    child: Text(
                      _cooldown > 0
                          ? '${_cooldown}s 后重发'
                          : _sending
                          ? '正在发送'
                          : '获取验证码',
                    ),
                  ),
                ],
              ),
              if (_smsMessage != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(
                    _smsMessage!,
                    style: const TextStyle(color: muted, fontSize: 12),
                  ),
                ),
            ] else ...[
              if (!widget.changeRequired) ...[
                TextFormField(
                  controller: _username,
                  autofillHints: const [AutofillHints.username],
                  textInputAction: TextInputAction.next,
                  decoration: const InputDecoration(labelText: '用户名'),
                  validator: (value) =>
                      value == null || value.trim().isEmpty ? '请输入用户名' : null,
                ),
                const SizedBox(height: 12),
              ],
              TextFormField(
                key: ValueKey(widget.changeRequired),
                controller: _password,
                obscureText: _obscure,
                autofillHints: [
                  widget.changeRequired
                      ? AutofillHints.newPassword
                      : AutofillHints.password,
                ],
                decoration: _passwordDecoration(
                  widget.changeRequired ? '新密码' : '密码',
                ),
                validator: (value) {
                  if (value == null || value.isEmpty) return '请输入密码';
                  if (widget.changeRequired &&
                      (value.runes.length < 8 || value.runes.length > 128)) {
                    return '密码长度须为 8 至 128 个字符';
                  }
                  return null;
                },
                onFieldSubmitted: widget.changeRequired
                    ? null
                    : (_) => _submit(),
              ),
              if (widget.changeRequired) ...[
                const SizedBox(height: 12),
                TextFormField(
                  controller: _confirmation,
                  obscureText: _obscure,
                  decoration: const InputDecoration(labelText: '确认新密码'),
                  validator: (value) =>
                      value == _password.text ? null : '两次输入的密码不一致',
                  onFieldSubmitted: (_) => _submit(),
                ),
              ],
            ],
            if (_error != null) ...[
              const SizedBox(height: 12),
              ErrorCard(_error!),
            ],
            const SizedBox(height: 18),
            FilledButton(
              onPressed: _busy || _sending ? null : _submit,
              style: FilledButton.styleFrom(minimumSize: const Size(0, 47)),
              child: Text(
                _busy
                    ? '处理中…'
                    : widget.changeRequired
                    ? '保存新密码'
                    : '登录',
              ),
            ),
          ],
        ),
      ),
    ),
  ], padding: const EdgeInsets.fromLTRB(23, 16, 23, 24));
}
