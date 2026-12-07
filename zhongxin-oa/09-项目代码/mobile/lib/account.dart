import 'package:material_ui/material_ui.dart';

import 'api.dart';
import 'files.dart';
import 'model.dart' as model;
import 'ui.dart';

class AccountHome extends StatelessWidget {
  const AccountHome({
    super.key,
    required this.user,
    required this.customer,
    required this.open,
    required this.logout,
    this.switchCustomer,
  });
  final model.Json user;
  final String customer;
  final void Function(String) open;
  final VoidCallback logout;
  final VoidCallback? switchCustomer;

  @override
  Widget build(BuildContext context) => pageList([
    const Text(
      '我的',
      style: TextStyle(fontSize: 27, fontWeight: FontWeight.w800),
    ),
    const SizedBox(height: 15),
    Panel(
      color: blush,
      padding: const EdgeInsets.all(17),
      child: Row(
        children: [
          accountAvatar(user['name'], radius: 28),
          const SizedBox(width: 13),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  model.text(user['name']),
                  style: const TextStyle(
                    fontSize: 20,
                    fontWeight: FontWeight.w800,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  customer,
                  style: const TextStyle(color: muted, fontSize: 12),
                ),
              ],
            ),
          ),
        ],
      ),
    ),
    const SizedBox(height: 15),
    Panel(
      child: Column(
        children: [
          _Menu(Icons.person_outline, '账户信息', () => open('account')),
          const Divider(height: 1, indent: 14, endIndent: 14),
          _Menu(Icons.group_outlined, '客户成员', () => open('members')),
          const Divider(height: 1, indent: 14, endIndent: 14),
          _Menu(Icons.verified_outlined, '我的签章', () => open('seals')),
          if (switchCustomer != null) ...[
            const Divider(height: 1, indent: 14, endIndent: 14),
            _Menu(Icons.swap_horiz, '切换客户', switchCustomer!),
          ],
          const Divider(height: 1, indent: 14, endIndent: 14),
          _Menu(Icons.logout, '退出登录', logout),
        ],
      ),
    ),
  ]);
}

class _Menu extends StatelessWidget {
  const _Menu(this.icon, this.label, this.onTap);
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => ListTile(
    onTap: onTap,
    leading: Icon(icon, color: brand, size: 19),
    title: Text(label, style: const TextStyle(fontSize: 14)),
    trailing: const Icon(Icons.chevron_right, size: 17, color: muted),
  );
}

class AccountInfo extends StatelessWidget {
  const AccountInfo({super.key, required this.user, required this.back});
  final model.Json user;
  final VoidCallback back;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      SubpageHeader('账户信息', back: back),
      Expanded(
        child: pageList([
          Panel(
            child: Column(
              children: [
                _info('用户名', model.text(user['username'])),
                const Divider(height: 1, indent: 14, endIndent: 14),
                _info('手机号', model.maskPhone(model.text(user['phone']))),
                const Divider(height: 1, indent: 14, endIndent: 14),
                _info('账号状态', user['active'] == false ? '已停用' : '已启用'),
              ],
            ),
          ),
        ]),
      ),
    ],
  );
}

Widget _info(String name, String value) => Padding(
  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 13),
  child: Row(
    children: [
      Expanded(
        child: Text(name, style: const TextStyle(color: muted, fontSize: 13)),
      ),
      Text(
        value,
        style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 14),
      ),
    ],
  ),
);

class CustomerMembers extends StatelessWidget {
  const CustomerMembers({
    super.key,
    required this.members,
    required this.ownId,
    required this.back,
    required this.refresh,
    required this.loading,
    this.error,
  });
  final List<model.Json> members;
  final String ownId;
  final VoidCallback back;
  final Future<void> Function() refresh;
  final bool loading;
  final String? error;
  @override
  Widget build(BuildContext context) {
    final active = members
        .where((member) => member['active'] != false)
        .toList();
    return Column(
      children: [
        SubpageHeader('客户成员', back: back),
        Expanded(
          child: pageList([
            if (error != null)
              ErrorCard(error!, retry: refresh)
            else if (loading)
              const Busy()
            else if (active.isEmpty)
              const EmptyPanel('暂无在用成员')
            else
              Panel(
                child: Column(
                  children: [
                    for (final (index, member) in active.indexed) ...[
                      if (index > 0)
                        const Divider(height: 1, indent: 14, endIndent: 14),
                      ListTile(
                        leading: accountAvatar(member['name'], radius: 18),
                        title: Text(
                          model.text(member['name']),
                          style: const TextStyle(
                            fontSize: 14,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        subtitle: Text(
                          model.text(member['username']),
                          style: const TextStyle(fontSize: 12, color: muted),
                        ),
                        trailing: member['id'] == ownId
                            ? const Text(
                                '本人',
                                style: TextStyle(color: brand, fontSize: 12),
                              )
                            : null,
                      ),
                    ],
                  ],
                ),
              ),
          ], onRefresh: refresh),
        ),
      ],
    );
  }
}

class MySeals extends StatefulWidget {
  const MySeals({
    super.key,
    required this.api,
    required this.customerId,
    required this.user,
    required this.back,
  });
  final OaiApi api;
  final String customerId;
  final model.Json user;
  final VoidCallback back;
  @override
  State<MySeals> createState() => _MySealsState();
}

class _MySealsState extends State<MySeals> {
  late Future<model.Json> _future = _load();
  bool _deleting = false;

  String get _path => widget.api.customer(widget.customerId, '/seals');
  Future<model.Json> _load() => widget.api.get(_path);

  Future<void> _refresh() async {
    final request = _load();
    setState(() => _future = request);
    try {
      await request;
    } catch (_) {
      // FutureBuilder presents the request error.
    }
  }

  Future<void> _add() async {
    final added = await showDialog<bool>(
      context: context,
      barrierDismissible: false,
      builder: (context) => _SealRegistration(
        api: widget.api,
        customerId: widget.customerId,
        path: _path,
      ),
    );
    if (!mounted || added != true) return;
    await _refresh();
  }

  Future<void> _view(model.Json seal) => showDialog<void>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text(model.text(seal['name'])),
      content: SizedBox(
        width: 370,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '统一社会信用代码  ${model.text(seal['creditCode'])}',
              style: const TextStyle(color: muted),
            ),
            const SizedBox(height: 8),
            for (final material in const {
              '营业执照': 'licenseId',
              '签章图片': 'imageId',
            }.entries)
              ListTile(
                contentPadding: EdgeInsets.zero,
                leading: const Glyph(Icons.image_outlined, size: 31),
                title: Text(material.key),
                trailing: const Icon(Icons.chevron_right),
                onTap: () => showFile(
                  context,
                  widget.api,
                  widget.customerId,
                  model.text(seal[material.value]),
                  material.key,
                ),
              ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('关闭'),
        ),
      ],
    ),
  );

  Future<void> _delete(model.Json seal) async {
    if (_deleting) return;
    final confirm = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('确认删除'),
        content: Text('确定删除「${model.text(seal['name'])}」的企业签章登记？'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('取消'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('删除'),
          ),
        ],
      ),
    );
    if (!mounted || confirm != true || _deleting) return;
    setState(() => _deleting = true);
    try {
      await widget.api.request(
        'DELETE',
        '$_path/${Uri.encodeComponent(model.text(seal['id']))}',
      );
      if (mounted) await _refresh();
    } catch (error) {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(errorMessage(error))));
      }
    } finally {
      if (mounted) setState(() => _deleting = false);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      SubpageHeader(
        '我的签章',
        back: widget.back,
        action: TextButton.icon(
          onPressed: _add,
          icon: const Icon(Icons.add, size: 15),
          label: const Text('添加签章', style: TextStyle(fontSize: 12)),
        ),
      ),
      Expanded(
        child: FutureBuilder<model.Json>(
          future: _future,
          builder: (context, snapshot) {
            final data = snapshot.data ?? {};
            final personal =
                model.object(data['personal'])['text'] ??
                widget.user['sealText'];
            final seals = model.objects(data['items']);
            return pageList([
              const SectionHeader('个人章'),
              Panel(
                padding: const EdgeInsets.all(14),
                child: Row(
                  children: [
                    ConstrainedBox(
                      constraints: const BoxConstraints(
                        minWidth: 70,
                        maxWidth: 150,
                      ),
                      child: Container(
                        alignment: Alignment.center,
                        padding: const EdgeInsets.symmetric(
                          horizontal: 7,
                          vertical: 10,
                        ),
                        decoration: BoxDecoration(
                          border: Border.all(color: brand, width: 2.4),
                          borderRadius: BorderRadius.circular(4),
                        ),
                        child: Text(
                          model.text(personal),
                          textAlign: TextAlign.center,
                          style: const TextStyle(
                            color: brand,
                            fontSize: 17,
                            fontWeight: FontWeight.w800,
                          ),
                        ),
                      ),
                    ),
                    const SizedBox(width: 13),
                    const Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            '本人个人章',
                            style: TextStyle(fontWeight: FontWeight.w700),
                          ),
                          Text(
                            '由账号管理员维护',
                            style: TextStyle(color: muted, fontSize: 12),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 9),
              const SectionHeader('企业签章'),
              if (snapshot.hasError)
                ErrorCard(errorMessage(snapshot.error!), retry: _refresh)
              else if (snapshot.connectionState == ConnectionState.waiting &&
                  snapshot.data == null)
                const Busy()
              else if (seals.isEmpty)
                const EmptyPanel('暂无企业签章')
              else
                for (final seal in seals) ...[
                  Panel(
                    padding: const EdgeInsets.all(11),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            FileThumbnail(
                              api: widget.api,
                              customerId: widget.customerId,
                              id: model.text(seal['imageId']),
                            ),
                            const SizedBox(width: 11),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    model.text(seal['name']),
                                    style: const TextStyle(
                                      fontWeight: FontWeight.w700,
                                    ),
                                  ),
                                  const SizedBox(height: 3),
                                  Text(
                                    model.text(seal['creditCode']),
                                    style: const TextStyle(
                                      color: muted,
                                      fontSize: 12,
                                    ),
                                  ),
                                  Text(
                                    model.shortDate(seal['createdAt']),
                                    style: const TextStyle(
                                      color: muted,
                                      fontSize: 12,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 5),
                        Wrap(
                          alignment: WrapAlignment.end,
                          spacing: 4,
                          children: [
                            TextButton(
                              onPressed: () => _view(seal),
                              child: const Text('查看资料'),
                            ),
                            TextButton(
                              onPressed: _deleting ? null : () => _delete(seal),
                              child: const Text('删除'),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 8),
                ],
            ], onRefresh: _refresh);
          },
        ),
      ),
    ],
  );
}

class _SealRegistration extends StatefulWidget {
  const _SealRegistration({
    required this.api,
    required this.customerId,
    required this.path,
  });
  final OaiApi api;
  final String customerId;
  final String path;
  @override
  State<_SealRegistration> createState() => _SealRegistrationState();
}

class _SealRegistrationState extends State<_SealRegistration> {
  final _form = GlobalKey<FormState>();
  final _name = TextEditingController();
  final _creditCode = TextEditingController();
  final _uploads = <String>{};
  String? _license;
  String? _image;
  String? _error;
  bool _saving = false;

  @override
  void dispose() {
    _name.dispose();
    _creditCode.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    if (_saving || _uploads.isNotEmpty || !_form.currentState!.validate()) {
      return;
    }
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      await widget.api.post(widget.path, {
        'name': _name.text.trim(),
        'creditCode': _creditCode.text.trim(),
        'licenseId': _license,
        'imageId': _image,
      });
      if (mounted) Navigator.pop(context, true);
    } catch (error) {
      if (mounted) setState(() => _error = errorMessage(error));
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  void _onBusy(String label, bool waiting) =>
      setState(() => waiting ? _uploads.add(label) : _uploads.remove(label));

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: !_saving,
    child: AlertDialog(
      title: const Text('添加企业签章'),
      content: SizedBox(
        width: 365,
        child: SingleChildScrollView(
          child: Form(
            key: _form,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: [
                TextFormField(
                  controller: _name,
                  enabled: !_saving,
                  decoration: const InputDecoration(labelText: '企业名称 *'),
                  validator: (value) =>
                      (value?.trim().isEmpty ?? true) ? '请填写企业名称' : null,
                ),
                const SizedBox(height: 12),
                TextFormField(
                  controller: _creditCode,
                  enabled: !_saving,
                  decoration: const InputDecoration(labelText: '统一社会信用代码 *'),
                  validator: (value) =>
                      (value?.trim().isEmpty ?? true) ? '请填写统一社会信用代码' : null,
                ),
                const SizedBox(height: 15),
                UploadControl(
                  api: widget.api,
                  customerId: widget.customerId,
                  label: '营业执照',
                  required: true,
                  imageOnly: true,
                  enabled: !_saving,
                  onBusy: (busy) => _onBusy('license', busy),
                  onChanged: (files) => _license = files.isEmpty
                      ? null
                      : model.text(files.first['id']),
                ),
                const SizedBox(height: 12),
                UploadControl(
                  api: widget.api,
                  customerId: widget.customerId,
                  label: '签章图片',
                  required: true,
                  imageOnly: true,
                  enabled: !_saving,
                  onBusy: (busy) => _onBusy('image', busy),
                  onChanged: (files) => _image = files.isEmpty
                      ? null
                      : model.text(files.first['id']),
                ),
                if (_error != null) ...[
                  const SizedBox(height: 10),
                  ErrorCard(_error!),
                ],
              ],
            ),
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _saving ? null : () => Navigator.pop(context),
          child: const Text('取消'),
        ),
        FilledButton(
          onPressed: _saving || _uploads.isNotEmpty ? null : _submit,
          child: Text(_saving ? '正在登记…' : '确认添加'),
        ),
      ],
    ),
  );
}
