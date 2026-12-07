typedef Json = Map<String, dynamic>;

Json object(Object? value) =>
    value is Map ? Map<String, dynamic>.from(value) : {};
List<Json> objects(Object? value) => value is List
    ? value.whereType<Map>().map(Map<String, dynamic>.from).toList()
    : [];
String text(Object? value) => value?.toString() ?? '';

const presetDirectory = <String, List<String>>{
  '日常业务': ['合同审批', '项目用印', '费用报销'],
  '人事': ['入职', '离职', '转正', '调动', '合同续签', '黑名单'],
  '公司治理与经营': [
    '合伙企业简易审批',
    '合伙人会议审批',
    '股东会审批',
    '董事会审批',
    '重大事项上报',
    '经营事项（非付款）',
    '经营事项（付款）',
    '证照章使用',
    '业务模式审批',
    '关联交易审批',
  ],
};

const presetKeys = <String, String>{
  '合同审批': 'contract',
  '项目用印': 'project-seal',
  '费用报销': 'expense',
  '入职': 'onboarding',
  '离职': 'offboarding',
  '转正': 'probation',
  '调动': 'transfer',
  '合同续签': 'renewal',
  '黑名单': 'blacklist',
  '合伙企业简易审批': 'partnership-simple',
  '合伙人会议审批': 'partnership-meeting',
  '股东会审批': 'shareholders',
  '董事会审批': 'board',
  '重大事项上报': 'major-matter',
  '经营事项（非付款）': 'business-matter',
  '经营事项（付款）': 'payment',
  '证照章使用': 'license-seal',
  '业务模式审批': 'business-model',
  '关联交易审批': 'related-transaction',
};

String? flowUnavailable(Json flow) {
  if (flow['enabled'] != true) return '未启用';
  if (flow['public'] != true) return '未开放';
  if (text(flow['id']).isEmpty) return '未配置';
  return null;
}

List<Json> flowChoices(List<Json> flows) {
  final used = <Json>{};
  final choices = <Json>[];
  for (final category in presetDirectory.entries) {
    for (final name in category.value) {
      final configured = flows
          .where(
            (flow) =>
                (flow['key'] == presetKeys[name] || flow['name'] == name) &&
                flow['preset'] != null &&
                flow['preset'] != false,
          )
          .firstOrNull;
      if (configured != null) used.add(configured);
      choices.add(
        configured ?? {'name': name, 'category': category.key, 'preset': true},
      );
    }
  }
  choices.addAll(
    flows.where(
      (flow) =>
          !used.contains(flow) &&
          ((flow['preset'] != null && flow['preset'] != false) ||
              flowUnavailable(flow) == null),
    ),
  );
  return choices;
}

String maskPhone(String raw) {
  final digits = raw
      .replaceAll(RegExp(r'[^0-9]'), '')
      .replaceFirst(RegExp(r'^86(?=\d{11}$)'), '');
  if (digits.length < 8) return '未登记';
  return '${digits.substring(0, 3)}••••${digits.substring(digits.length - 4)}';
}

const statuses = {
  'pending': '审批中',
  'approved': '已通过',
  'rejected': '已驳回',
  'withdrawn': '已撤回',
  'cancelled': '已取消',
  'skipped': '已跳过',
  'waiting': '待流转',
};

const approvalViews = {
  'pending': '待处理',
  'mine': '我发起',
  'processed': '已处理',
  'cc': '抄送我',
  'history': '历史记录',
};

String actionLabel(String action) =>
    const {
      'submit': '发起申请',
      'submitted': '发起申请',
      'approve': '同意',
      'approved': '同意',
      'reject': '驳回',
      'rejected': '驳回',
      'remind': '催办',
      'reminded': '催办',
    }[action] ??
    action;

String shortDate(Object? date, {bool time = false, bool monthOnly = false}) {
  final parsed = DateTime.tryParse(text(date));
  if (parsed == null) return text(date);
  // All approval dates are displayed in the customer's China Standard Time.
  final local = parsed.toUtc().add(const Duration(hours: 8));
  String padded(int value) => value.toString().padLeft(2, '0');
  if (monthOnly) return '${padded(local.month)}/${padded(local.day)}';
  final day = '${local.year}-${padded(local.month)}-${padded(local.day)}';
  return time ? '$day ${padded(local.hour)}:${padded(local.minute)}' : day;
}

String initials(Object? value) {
  final runes = text(value).runes.toList();
  return runes.isEmpty
      ? '员'
      : String.fromCharCodes(
          runes.skip(runes.length > 2 ? runes.length - 2 : 0),
        );
}
