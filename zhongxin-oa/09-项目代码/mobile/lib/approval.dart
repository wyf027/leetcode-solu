import 'dart:math';

import 'package:material_ui/material_ui.dart';

import 'api.dart';
import 'files.dart';
import 'model.dart' as model;
import 'ui.dart';

Future<model.Json?> chooseWorkflow(
  BuildContext context,
  List<model.Json> flows,
) => showDialog<model.Json>(
  context: context,
  builder: (context) {
    final choices = model.flowChoices(flows);
    final sections = <String, List<model.Json>>{};
    for (final flow in choices) {
      final category = flow['preset'] == false || flow['preset'] == null
          ? '客户自定义流程'
          : model.text(flow['category']);
      (sections[category.isEmpty ? '其他流程' : category] ??= []).add(flow);
    }

    return Dialog(
      insetPadding: const EdgeInsets.all(18),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: 370,
          maxHeight: MediaQuery.sizeOf(context).height * .81,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 5, 6, 5),
              child: Row(
                children: [
                  const Expanded(
                    child: Text(
                      '从模板新建',
                      style: TextStyle(
                        fontSize: 18,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                  IconButton(
                    tooltip: '关闭弹窗',
                    onPressed: () => Navigator.pop(context),
                    icon: const Icon(Icons.close),
                  ),
                ],
              ),
            ),
            const Divider(height: 1),
            Flexible(
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(15, 10, 15, 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    for (final section in sections.entries) ...[
                      Padding(
                        padding: const EdgeInsets.only(top: 7, bottom: 7),
                        child: Text(
                          section.key,
                          style: const TextStyle(
                            color: muted,
                            fontSize: 12,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                      Wrap(
                        spacing: 7,
                        runSpacing: 6,
                        children: [
                          for (final flow in section.value)
                            OutlinedButton(
                              onPressed: model.flowUnavailable(flow) == null
                                  ? () => Navigator.pop(context, flow)
                                  : null,
                              style: OutlinedButton.styleFrom(
                                side: const BorderSide(color: line),
                                backgroundColor: surface,
                                disabledBackgroundColor: surface,
                                disabledForegroundColor: muted,
                                minimumSize: const Size(0, 44),
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 11,
                                  vertical: 7,
                                ),
                              ),
                              child: Text(
                                [
                                  model.text(flow['name']),
                                  if (model.flowUnavailable(flow)
                                      case final reason?)
                                    reason,
                                ].join('  '),
                                style: const TextStyle(fontSize: 12),
                              ),
                            ),
                        ],
                      ),
                    ],
                  ],
                ),
              ),
            ),
            const Divider(height: 1),
            Padding(
              padding: const EdgeInsets.all(12),
              child: SizedBox(
                width: double.infinity,
                child: OutlinedButton(
                  onPressed: () => Navigator.pop(context),
                  child: const Text('关闭'),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  },
);

class DraftPage extends StatefulWidget {
  const DraftPage({
    super.key,
    required this.api,
    required this.customerId,
    required this.flow,
    required this.back,
    required this.onSubmitted,
  });
  final OaiApi api;
  final String customerId;
  final model.Json flow;
  final VoidCallback back;
  final ValueChanged<model.Json> onSubmitted;

  @override
  State<DraftPage> createState() => _DraftPageState();
}

class _DraftPageState extends State<DraftPage> {
  final _form = GlobalKey<FormState>();
  final _values = <String, dynamic>{};
  final _uploads = <String>{};
  final _requestId =
      '${DateTime.now().microsecondsSinceEpoch}-${Random.secure().nextInt(1 << 30)}';
  bool _busy = false;
  String? _error;

  List<model.Json> get _fields {
    final fields = model.objects(widget.flow['fields']);
    if (!fields.any((field) => field['id'] == 'title')) {
      fields.insert(0, {
        'id': 'title',
        'label': '申请标题',
        'type': 'text',
        'required': true,
      });
    }
    return fields;
  }

  Future<void> _submit() async {
    if (_busy || _uploads.isNotEmpty || !_form.currentState!.validate()) return;
    FocusScope.of(context).unfocus();
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final approval = await widget.api.post(
        widget.api.customer(widget.customerId, '/approvals'),
        {
          'flowId': widget.flow['id'],
          'version': widget.flow['version'],
          'title': _values['title'],
          'values': Map<String, dynamic>.of(_values),
          'requestId': _requestId,
        },
      );
      if (mounted) widget.onSubmitted(approval);
    } catch (error) {
      if (mounted) setState(() => _error = errorMessage(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  String? _validate(String? value, String name, String type, bool required) {
    final trimmed = value?.trim() ?? '';
    if (trimmed.isEmpty) return required ? '请填写$name' : null;
    if (type == 'money' && !RegExp(r'^\d+(\.\d{1,2})?$').hasMatch(trimmed)) {
      return '请输入金额，最多保留两位小数';
    }
    if (type == 'number' && (num.tryParse(trimmed)?.isFinite != true)) {
      return '请输入有效数字';
    }
    return null;
  }

  Widget _field(model.Json field) {
    final id = model.text(field['id']);
    final label = model.text(field['label']);
    final type = model.text(field['type']);
    final required = id == 'title' || field['required'] == true;
    final caption = '$label${required ? ' *' : ''}';
    if (type == 'attachment' || type == 'image') {
      return UploadControl(
        key: ValueKey(id),
        api: widget.api,
        customerId: widget.customerId,
        label: label,
        required: required,
        multiple: true,
        enabled: !_busy,
        imageOnly: type == 'image',
        onBusy: (busy) =>
            setState(() => busy ? _uploads.add(id) : _uploads.remove(id)),
        onChanged: (items) =>
            _values[id] = items.map((item) => item['id']).toList(),
      );
    }
    if (type == 'select') {
      final options = (field['options'] as List? ?? [])
          .map(model.text)
          .where((option) => option.isNotEmpty)
          .toSet();
      return DropdownButtonFormField<String>(
        key: ValueKey(id),
        isExpanded: true,
        decoration: InputDecoration(labelText: caption),
        items: options
            .map(
              (option) => DropdownMenuItem(value: option, child: Text(option)),
            )
            .toList(),
        onChanged: _busy ? null : (value) => _values[id] = value,
        validator: (value) => required && value == null ? '请选择$label' : null,
      );
    }
    if (type == 'date') {
      return FormField<String>(
        key: ValueKey(id),
        validator: (value) => required && value == null ? '请选择$label' : null,
        builder: (field) => InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: _busy
              ? null
              : () async {
                  final date = await showDatePicker(
                    context: context,
                    firstDate: DateTime(1900),
                    lastDate: DateTime(2200),
                    initialDate:
                        DateTime.tryParse(field.value ?? '') ?? DateTime.now(),
                  );
                  if (date == null || !mounted) return;
                  final formatted =
                      '${date.year}-${date.month.toString().padLeft(2, '0')}-${date.day.toString().padLeft(2, '0')}';
                  field.didChange(formatted);
                  _values[id] = formatted;
                },
          child: InputDecorator(
            decoration: InputDecoration(
              labelText: caption,
              errorText: field.errorText,
              suffixIcon: const Icon(Icons.calendar_today_outlined, size: 17),
            ),
            child: Text(
              field.value ?? '选择日期',
              style: TextStyle(color: field.value == null ? muted : ink),
            ),
          ),
        ),
      );
    }
    return TextFormField(
      key: ValueKey(id),
      enabled: !_busy,
      decoration: InputDecoration(
        labelText: caption,
        prefixText: type == 'money' ? '¥ ' : null,
      ),
      maxLines: type == 'textarea' ? 4 : 1,
      keyboardType: (type == 'number' || type == 'money')
          ? TextInputType.numberWithOptions(
              decimal: true,
              signed: type == 'number',
            )
          : type == 'textarea'
          ? TextInputType.multiline
          : TextInputType.text,
      onChanged: (value) => _values[id] = value.trim(),
      validator: (value) => _validate(value, label, type, required),
    );
  }

  @override
  Widget build(BuildContext context) {
    final flow = widget.flow;
    return Column(
      children: [
        SubpageHeader('填写申请', back: widget.back),
        Expanded(
          child: pageList([
            Panel(
              padding: const EdgeInsets.all(14),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  FlowGlyph(model.text(flow['name']), size: 43),
                  const SizedBox(width: 11),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          model.text(flow['name']),
                          style: const TextStyle(
                            fontWeight: FontWeight.w800,
                            fontSize: 18,
                          ),
                        ),
                        if (model.text(flow['description']).isNotEmpty)
                          Text(
                            model.text(flow['description']),
                            style: const TextStyle(color: muted, fontSize: 12),
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 14),
            Panel(
              padding: const EdgeInsets.all(13),
              child: Form(
                key: _form,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final (index, field) in _fields.indexed) ...[
                      if (index > 0) const SizedBox(height: 15),
                      _field(field),
                    ],
                    if (_error != null) ...[
                      const SizedBox(height: 12),
                      ErrorCard(_error!),
                    ],
                    const SizedBox(height: 14),
                    FilledButton(
                      onPressed: _busy || _uploads.isNotEmpty ? null : _submit,
                      style: FilledButton.styleFrom(
                        minimumSize: const Size(0, 45),
                      ),
                      child: Text(_busy ? '正在提交…' : '提交申请'),
                    ),
                  ],
                ),
              ),
            ),
          ]),
        ),
      ],
    );
  }
}

class ApprovalDetail extends StatefulWidget {
  const ApprovalDetail({
    super.key,
    required this.api,
    required this.customerId,
    required this.ownId,
    required this.record,
    required this.back,
    required this.updated,
  });
  final OaiApi api;
  final String customerId;
  final String ownId;
  final model.Json record;
  final VoidCallback back;
  final ValueChanged<model.Json> updated;

  @override
  State<ApprovalDetail> createState() => _ApprovalDetailState();
}

class _ApprovalDetailState extends State<ApprovalDetail> {
  bool _reminding = false;

  String get _path => widget.api.customer(
    widget.customerId,
    '/approvals/${Uri.encodeComponent(model.text(widget.record['id']))}',
  );

  Future<void> _remind() async {
    if (_reminding) return;
    setState(() => _reminding = true);
    try {
      await widget.api.post('$_path/remind');
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text('已发送催办提醒')));
    } catch (error) {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(errorMessage(error))));
      }
    } finally {
      if (mounted) setState(() => _reminding = false);
    }
  }

  Future<void> _decide(String action, String stepId) async {
    final approval = await showDialog<model.Json>(
      context: context,
      barrierDismissible: false,
      builder: (context) => _DecisionDialog(
        api: widget.api,
        path: '$_path/decision',
        action: action,
        stepId: stepId,
      ),
    );
    if (!mounted || approval == null) return;
    widget.updated(approval);
  }

  Widget _attachments(List<model.Json> files) => Column(
    children: [
      for (final file in files)
        ListTile(
          dense: true,
          contentPadding: const EdgeInsets.symmetric(horizontal: 11),
          leading: const Glyph(Icons.attach_file, size: 31),
          title: Text(
            model.text(file['name']).isEmpty
                ? '查看附件'
                : model.text(file['name']),
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
          ),
          trailing: const Icon(Icons.chevron_right, size: 17),
          onTap: () => showFile(
            context,
            widget.api,
            widget.customerId,
            model.text(file['id']),
            '审批附件',
          ),
        ),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final record = widget.record;
    final status = model.text(record['status']);
    final fields = model.objects(record['fields']);
    final values = model.object(record['values']);
    final attachments = model.objects(record['attachments']);
    final steps = model.objects(record['steps']);
    final history = model.objects(record['history']);
    final current = steps
        .where((step) => step['status'] == 'pending')
        .firstOrNull;
    final canDecide = record['canDecide'] == true;
    final canRemind =
        record['canRemind'] == true ||
        (record['canRemind'] == null &&
            status == 'pending' &&
            record['applicantId'] == widget.ownId &&
            current?['active'] != false);
    final stepId = model.text(record['currentStepId'] ?? current?['id']);

    return Column(
      children: [
        SubpageHeader('审批详情', back: widget.back),
        Expanded(
          child: pageList([
            Panel(
              padding: const EdgeInsets.all(14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      FlowGlyph(model.text(record['flowName']), size: 41),
                      const SizedBox(width: 9),
                      Expanded(
                        child: Text(
                          model.text(record['title']),
                          style: const TextStyle(
                            fontWeight: FontWeight.w800,
                            fontSize: 19,
                          ),
                        ),
                      ),
                      const SizedBox(width: 5),
                      StatusTag(status),
                    ],
                  ),
                  const SizedBox(height: 10),
                  Text(
                    [
                      model.text(record['number']),
                      '第 ${record['round'] ?? 1} 轮',
                    ].join(' · '),
                    style: const TextStyle(color: muted, fontSize: 12),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    [
                      model.text(record['flowName']),
                      model.text(record['applicantName']),
                      model.shortDate(record['createdAt'], time: true),
                    ].where((part) => part.isNotEmpty).join(' · '),
                    style: const TextStyle(color: muted, fontSize: 12),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 8),
            const SectionHeader('申请内容'),
            Panel(
              padding: const EdgeInsets.symmetric(vertical: 4, horizontal: 10),
              child: Column(
                children: [
                  for (final field in fields.where(
                    (field) =>
                        field['type'] != 'attachment' &&
                        field['type'] != 'image',
                  ))
                    Padding(
                      padding: const EdgeInsets.symmetric(
                        vertical: 8,
                        horizontal: 4,
                      ),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Expanded(
                            flex: 2,
                            child: Text(
                              model.text(field['label']),
                              style: const TextStyle(
                                color: muted,
                                fontSize: 13,
                              ),
                            ),
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            flex: 4,
                            child: Text(
                              model
                                      .text(
                                        values[field['id']] ??
                                            (field['id'] == 'title'
                                                ? record['title']
                                                : ''),
                                      )
                                      .trim()
                                      .isEmpty
                                  ? '—'
                                  : '${field['type'] == 'money' ? '¥ ' : ''}${model.text(values[field['id']] ?? record['title'])}',
                              style: const TextStyle(
                                fontWeight: FontWeight.w600,
                                fontSize: 13,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  if (fields.isEmpty)
                    const Padding(
                      padding: EdgeInsets.all(8),
                      child: Text('暂无其他表单字段', style: TextStyle(color: muted)),
                    ),
                ],
              ),
            ),
            if (attachments.isNotEmpty ||
                fields.any((field) => field['type'] == 'attachment')) ...[
              const SizedBox(height: 8),
              const SectionHeader('附件'),
              if (attachments.isNotEmpty)
                Panel(child: _attachments(attachments))
              else if (fields.any(
                (field) =>
                    values[field['id']] is List &&
                    (values[field['id']] as List).isNotEmpty,
              ))
                Panel(
                  child: _attachments([
                    for (final field in fields.where(
                      (field) =>
                          field['type'] == 'attachment' &&
                          values[field['id']] is List,
                    ))
                      for (final id in values[field['id']] as List)
                        {'id': id, 'name': field['label']},
                  ]),
                )
              else
                const EmptyPanel('暂无附件'),
            ],
            const SizedBox(height: 8),
            const SectionHeader('审批路径'),
            Panel(
              padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 6),
              child: Column(
                children: [
                  _TimelineEntry(
                    icon: Icons.send_outlined,
                    title: '提交申请',
                    description: model.text(record['applicantName']),
                    tag: const StatusTag('approved'),
                  ),
                  for (final step in steps)
                    _TimelineEntry(
                      icon: step['status'] == 'approved'
                          ? Icons.check
                          : Icons.person_outline,
                      title: model.text(step['label']),
                      description: [
                        model.text(step['approverName']),
                        if (step['active'] == false) '账号已停用',
                      ].where((value) => value.isNotEmpty).join(' · '),
                      tag: StatusTag(model.text(step['status'])),
                      disabled: step['active'] == false,
                    ),
                  _TimelineEntry(
                    icon: Icons.flag_outlined,
                    title: '结束',
                    description: '',
                    tag: StatusTag(status == 'pending' ? 'waiting' : status),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 8),
            const SectionHeader('历史记录'),
            if (history.isEmpty)
              const EmptyPanel('暂无历史记录')
            else
              Panel(
                padding: const EdgeInsets.symmetric(
                  horizontal: 13,
                  vertical: 6,
                ),
                child: Column(
                  children: [
                    for (final entry in history.reversed)
                      _TimelineEntry(
                        icon: Icons.history,
                        title: model.actionLabel(model.text(entry['action'])),
                        description:
                            [
                                  model.text(entry['by']),
                                  model.shortDate(entry['at'], time: true),
                                  if (model.text(entry['comment']).isNotEmpty)
                                    '\n${model.text(entry['comment'])}',
                                ]
                                .where((value) => value.isNotEmpty)
                                .join(' · ')
                                .replaceAll(' · \n', '\n'),
                      ),
                  ],
                ),
              ),
          ]),
        ),
        if (canDecide || canRemind)
          Material(
            color: Colors.white,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(14, 6, 14, 6),
              child: Row(
                children: [
                  if (canDecide) ...[
                    Expanded(
                      child: OutlinedButton(
                        onPressed: () => _decide('reject', stepId),
                        child: const Text('驳回'),
                      ),
                    ),
                    const SizedBox(width: 9),
                    Expanded(
                      child: FilledButton(
                        onPressed: () => _decide('approve', stepId),
                        child: const Text('同意'),
                      ),
                    ),
                  ] else
                    Expanded(
                      child: OutlinedButton.icon(
                        onPressed: _reminding ? null : _remind,
                        icon: const Icon(
                          Icons.notifications_active_outlined,
                          size: 17,
                        ),
                        label: Text(_reminding ? '发送中…' : '催办'),
                      ),
                    ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}

class _TimelineEntry extends StatelessWidget {
  const _TimelineEntry({
    required this.icon,
    required this.title,
    required this.description,
    this.tag,
    this.disabled = false,
  });
  final IconData icon;
  final String title;
  final String description;
  final Widget? tag;
  final bool disabled;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 7),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Glyph(icon, size: 29, background: disabled ? surface : blush),
        const SizedBox(width: 8),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                title,
                style: const TextStyle(
                  fontWeight: FontWeight.w700,
                  fontSize: 13,
                ),
              ),
              if (description.isNotEmpty)
                Text(
                  description,
                  style: TextStyle(
                    color: disabled ? brand : muted,
                    fontSize: 12,
                  ),
                ),
            ],
          ),
        ),
        if (tag != null) ...[const SizedBox(width: 6), tag!],
      ],
    ),
  );
}

class _DecisionDialog extends StatefulWidget {
  const _DecisionDialog({
    required this.api,
    required this.path,
    required this.action,
    required this.stepId,
  });
  final OaiApi api;
  final String path;
  final String action;
  final String stepId;

  @override
  State<_DecisionDialog> createState() => _DecisionDialogState();
}

class _DecisionDialogState extends State<_DecisionDialog> {
  final _comment = TextEditingController();
  bool _busy = false;
  String? _error;
  bool get _rejecting => widget.action == 'reject';

  @override
  void dispose() {
    _comment.dispose();
    super.dispose();
  }

  Future<void> _confirm() async {
    if (_busy) return;
    setState(() {
      _error = null;
      _busy = true;
    });
    try {
      final record = await widget.api.post(widget.path, {
        'action': widget.action,
        'comment': _comment.text.trim(),
        if (widget.stepId.isNotEmpty) 'stepId': widget.stepId,
      });
      if (mounted) Navigator.pop(context, record);
    } catch (error) {
      if (mounted) setState(() => _error = errorMessage(error));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: !_busy,
    child: AlertDialog(
      title: Text(_rejecting ? '驳回申请' : '同意审批'),
      content: SizedBox(
        width: 345,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: _comment,
                enabled: !_busy,
                minLines: 3,
                maxLines: 5,
                decoration: const InputDecoration(
                  labelText: '审批意见',
                  alignLabelWithHint: true,
                ),
              ),
              if (_error != null) ...[
                const SizedBox(height: 8),
                ErrorCard(_error!),
              ],
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _busy ? null : () => Navigator.pop(context),
          child: const Text('取消'),
        ),
        FilledButton(
          onPressed: _busy ? null : _confirm,
          child: Text(
            _busy
                ? '提交中…'
                : _rejecting
                ? '确认驳回'
                : '确认同意',
          ),
        ),
      ],
    ),
  );
}
