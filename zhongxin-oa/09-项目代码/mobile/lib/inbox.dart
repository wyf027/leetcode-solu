import 'package:material_ui/material_ui.dart';

import 'model.dart' as model;
import 'ui.dart';

class Workbench extends StatelessWidget {
  const Workbench({
    super.key,
    required this.customer,
    required this.user,
    required this.pending,
    required this.pendingCount,
    required this.recent,
    required this.flows,
    required this.unread,
    required this.openInbox,
    required this.openNotifications,
    required this.chooseFlow,
    required this.beginFlow,
    required this.openApproval,
    required this.refresh,
    this.error,
    this.loading = false,
  });
  final String customer;
  final String user;
  final List<model.Json> pending;
  final int pendingCount;
  final List<model.Json> recent;
  final List<model.Json> flows;
  final bool unread;
  final String? error;
  final bool loading;
  final void Function(String filter) openInbox;
  final VoidCallback openNotifications;
  final VoidCallback chooseFlow;
  final void Function(model.Json) beginFlow;
  final void Function(String) openApproval;
  final Future<void> Function() refresh;

  @override
  Widget build(BuildContext context) {
    final commonFlows = flows
        .where((flow) => model.flowUnavailable(flow) == null)
        .take(4);
    return pageList([
      Row(
        children: [
          const Icon(Icons.apartment_outlined, color: muted, size: 15),
          const SizedBox(width: 5),
          Flexible(
            child: Text(
              customer,
              style: const TextStyle(color: muted, fontSize: 12),
            ),
          ),
        ],
      ),
      const SizedBox(height: 9),
      Row(
        children: [
          Expanded(
            child: Text(
              '你好，$user',
              style: const TextStyle(fontSize: 25, fontWeight: FontWeight.w800),
            ),
          ),
          RoundAction(
            icon: Icons.notifications_none,
            label: '审批通知',
            onPressed: openNotifications,
            active: unread,
          ),
        ],
      ),
      const SizedBox(height: 12),
      if (error != null) ...[
        ErrorCard(error!, retry: refresh),
        const SizedBox(height: 10),
      ],
      Panel(
        radius: 19,
        child: InkWell(
          onTap: () => openInbox('pending'),
          child: Stack(
            children: [
              const Positioned.fill(child: CustomPaint(painter: _HeroRings())),
              Padding(
                padding: const EdgeInsets.fromLTRB(19, 14, 19, 15),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Row(
                      children: [
                        Icon(Icons.inbox_outlined, size: 17),
                        SizedBox(width: 5),
                        Text('我的待办', style: TextStyle(fontSize: 12)),
                      ],
                    ),
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.baseline,
                      textBaseline: TextBaseline.alphabetic,
                      children: [
                        Text(
                          loading && pending.isEmpty ? '–' : '$pendingCount',
                          style: const TextStyle(
                            fontWeight: FontWeight.w800,
                            fontSize: 48,
                            height: 1.16,
                          ),
                        ),
                        const SizedBox(width: 8),
                        const Text('项待处理', style: TextStyle(fontSize: 12)),
                      ],
                    ),
                    const SizedBox(height: 6),
                    const Row(
                      children: [
                        Text('进入待办列表', style: TextStyle(fontSize: 11)),
                        SizedBox(width: 6),
                        Icon(Icons.arrow_forward, size: 15),
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
      const SizedBox(height: 12),
      Panel(
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 3),
          child: Row(
            children: [
              _Shortcut('发起审批', Icons.add_box_outlined, chooseFlow),
              _Shortcut(
                '我发起的',
                Icons.list_alt_outlined,
                () => openInbox('mine'),
              ),
              _Shortcut(
                '我已处理',
                Icons.check,
                () => openInbox('processed'),
                background: violet,
                foreground: const Color(0xff695495),
              ),
              _Shortcut(
                '通知中心',
                Icons.notifications_none,
                openNotifications,
                background: amber,
                foreground: const Color(0xff896023),
              ),
            ],
          ),
        ),
      ),
      const SizedBox(height: 8),
      SectionHeader('我的待办', action: '全部', onAction: () => openInbox('pending')),
      if (pending.isNotEmpty)
        Panel(
          child: Column(
            children: [
              for (final (index, item) in pending.take(3).indexed) ...[
                if (index > 0)
                  const Divider(
                    height: 1,
                    indent: 13,
                    endIndent: 13,
                    color: rose,
                  ),
                ApprovalRow(
                  item: item,
                  compact: true,
                  onTap: () => openApproval(model.text(item['id'])),
                ),
              ],
            ],
          ),
        )
      else if (loading)
        const Busy()
      else
        const EmptyPanel('待办已清空', description: '收到新的审批任务后会显示在这里'),
      const SizedBox(height: 8),
      SectionHeader('常用流程', action: '更多', onAction: chooseFlow),
      if (commonFlows.isEmpty)
        const EmptyPanel('暂无可发起的流程')
      else
        LayoutBuilder(
          builder: (context, constraints) => Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final flow in commonFlows)
                SizedBox(
                  width: (constraints.maxWidth - 8) / 2,
                  child: Panel(
                    child: InkWell(
                      onTap: () => beginFlow(flow),
                      child: Padding(
                        padding: const EdgeInsets.all(8),
                        child: Row(
                          children: [
                            FlowGlyph(model.text(flow['name']), size: 28),
                            const SizedBox(width: 7),
                            Expanded(
                              child: Text(
                                model.text(flow['name']),
                                style: const TextStyle(
                                  fontSize: 12,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      if (recent.isNotEmpty) ...[
        const SizedBox(height: 8),
        SectionHeader('最近发起', action: '全部', onAction: () => openInbox('mine')),
        Panel(
          child: Column(
            children: [
              for (final item in recent.take(2))
                ApprovalRow(
                  item: item,
                  compact: true,
                  onTap: () => openApproval(model.text(item['id'])),
                ),
            ],
          ),
        ),
      ],
    ], onRefresh: refresh);
  }
}

class _HeroRings extends CustomPainter {
  const _HeroRings();
  @override
  void paint(Canvas canvas, Size size) {
    final center = Offset(size.width * 1.03, size.height * .43);
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 19;
    for (final (index, color) in const [
      Color(0xfff9eeee),
      Color(0xfff9e4e6),
      Color(0xfff4cdd0),
    ].indexed) {
      if (size.width > 250) {
        canvas.drawCircle(
          center,
          size.height * 1.35 - index * 19,
          paint..color = color,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_HeroRings oldDelegate) => false;
}

class _Shortcut extends StatelessWidget {
  const _Shortcut(
    this.label,
    this.icon,
    this.onTap, {
    this.background = rose,
    this.foreground = brand,
  });
  final String label;
  final IconData icon;
  final VoidCallback onTap;
  final Color background;
  final Color foreground;

  @override
  Widget build(BuildContext context) => Expanded(
    child: InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(10),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 4),
        child: Column(
          children: [
            Glyph(icon, background: background, foreground: foreground),
            const SizedBox(height: 5),
            Text(
              label,
              textAlign: TextAlign.center,
              style: const TextStyle(fontSize: 11),
            ),
          ],
        ),
      ),
    ),
  );
}

class ApprovalRow extends StatelessWidget {
  const ApprovalRow({
    super.key,
    required this.item,
    required this.onTap,
    this.compact = false,
  });
  final model.Json item;
  final VoidCallback onTap;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final flow = model.text(item['flowName']);
    final status = model.text(item['status']);
    final date = model.shortDate(item['createdAt'], monthOnly: compact);
    final applicant = model.text(item['applicantName']);
    final approver = model.text(item['currentApproverName']);
    final values = model.object(item['values']);
    final amount = model.text(values['amount']);
    final attachmentCount = values.values.whereType<List>().fold<int>(
      0,
      (count, value) => count + value.length,
    );
    final details = [
      model.text(item['number']),
      '第 ${item['round'] ?? 1} 轮',
      if (approver.isNotEmpty) approver,
    ];
    final minor = TextStyle(color: muted, fontSize: compact ? 11 : 12);
    return InkWell(
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(11, 12, 10, 12),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            FlowGlyph(flow, size: compact ? 36 : 31),
            const SizedBox(width: 9),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    model.text(item['title']),
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontSize: 14,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 3),
                  if (compact)
                    Text(
                      [
                        applicant,
                        flow,
                      ].where((part) => part.isNotEmpty).join(' · '),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: minor,
                    )
                  else ...[
                    Wrap(
                      spacing: 8,
                      children: [
                        Text(
                          flow,
                          style: const TextStyle(
                            color: brand,
                            fontSize: 12,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        if (amount.isNotEmpty)
                          Text('¥ $amount', style: minor)
                        else if (attachmentCount > 0)
                          Text('$attachmentCount 份发起人附件', style: minor),
                      ],
                    ),
                    Text(
                      [
                        applicant,
                        date,
                      ].where((part) => part.isNotEmpty).join('   '),
                      style: minor,
                    ),
                    Text(
                      details.where((part) => part.isNotEmpty).join(' · '),
                      style: minor,
                    ),
                  ],
                ],
              ),
            ),
            if (status.isNotEmpty) ...[
              const SizedBox(width: 4),
              Column(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  StatusTag(status),
                  if (compact && date.isNotEmpty) ...[
                    const SizedBox(height: 4),
                    Text(date, style: minor),
                  ],
                ],
              ),
            ],
            if (!compact)
              const Padding(
                padding: EdgeInsets.only(left: 3, top: 17),
                child: Icon(Icons.chevron_right, size: 12, color: muted),
              ),
          ],
        ),
      ),
    );
  }
}

class ApprovalInbox extends StatelessWidget {
  const ApprovalInbox({
    super.key,
    required this.activeView,
    required this.onView,
    required this.items,
    required this.counts,
    required this.search,
    required this.onSearch,
    required this.status,
    required this.onStatus,
    required this.onStart,
    required this.onNotifications,
    required this.openApproval,
    required this.refresh,
    required this.loading,
    required this.unread,
    this.error,
  });
  final String activeView;
  final void Function(String) onView;
  final List<model.Json> items;
  final model.Json counts;
  final TextEditingController search;
  final ValueChanged<String> onSearch;
  final String status;
  final ValueChanged<String> onStatus;
  final VoidCallback onStart;
  final VoidCallback onNotifications;
  final void Function(String) openApproval;
  final Future<void> Function() refresh;
  final bool loading;
  final bool unread;
  final String? error;

  Future<void> _showFilters(BuildContext context) async {
    final selection = await showModalBottomSheet<String>(
      context: context,
      showDragHandle: true,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Text(
              '筛选审批状态',
              style: TextStyle(fontSize: 17, fontWeight: FontWeight.w700),
            ),
            for (final entry in const {
              '': '全部状态',
              'pending': '审批中',
              'approved': '已通过',
              'rejected': '已驳回',
            }.entries)
              ListTile(
                title: Text(entry.value),
                trailing: status == entry.key
                    ? const Icon(Icons.check, color: brand)
                    : null,
                onTap: () => Navigator.pop(context, entry.key),
              ),
          ],
        ),
      ),
    );
    if (selection != null) onStatus(selection);
  }

  @override
  Widget build(BuildContext context) {
    final results = items
        .where((item) => status.isEmpty || item['status'] == status)
        .toList();
    return ColoredBox(
      color: Colors.white,
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 7, 16, 8),
            child: Row(
              children: [
                const Expanded(
                  child: Text(
                    '审批',
                    style: TextStyle(fontWeight: FontWeight.w800, fontSize: 21),
                  ),
                ),
                OutlinedButton.icon(
                  onPressed: onStart,
                  icon: const Icon(Icons.add_box_outlined, size: 16),
                  label: const Text('发起申请'),
                  style: OutlinedButton.styleFrom(
                    backgroundColor: surface,
                    foregroundColor: ink,
                    side: const BorderSide(color: line),
                    padding: const EdgeInsets.symmetric(horizontal: 10),
                  ),
                ),
                const SizedBox(width: 5),
                RoundAction(
                  icon: Icons.notifications_none,
                  label: '审批通知',
                  onPressed: onNotifications,
                  active: unread,
                ),
              ],
            ),
          ),
          const Divider(height: 1, color: surface),
          Expanded(
            child: pageList([
              Panel(
                color: surface,
                radius: 25,
                padding: const EdgeInsets.all(3),
                child: Row(
                  children: [
                    for (final entry in model.approvalViews.entries)
                      Expanded(
                        child: Semantics(
                          selected: entry.key == activeView,
                          button: true,
                          child: InkWell(
                            onTap: () => onView(entry.key),
                            borderRadius: BorderRadius.circular(24),
                            child: Ink(
                              height: 44,
                              decoration: BoxDecoration(
                                color: entry.key == activeView
                                    ? blush
                                    : Colors.transparent,
                                borderRadius: BorderRadius.circular(24),
                              ),
                              child: Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                children: [
                                  FittedBox(
                                    fit: BoxFit.scaleDown,
                                    child: Text(
                                      entry.value,
                                      maxLines: 1,
                                      style: TextStyle(
                                        fontSize: 12,
                                        color: entry.key == activeView
                                            ? brand
                                            : muted,
                                      ),
                                    ),
                                  ),
                                  Text(
                                    '${counts[entry.key] ?? (entry.key == activeView && !loading ? items.length : '–')}',
                                    style: TextStyle(
                                      fontSize: 10,
                                      color: entry.key == activeView
                                          ? brand
                                          : muted,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ),
              const SizedBox(height: 15),
              Row(
                children: [
                  Expanded(
                    child: TextField(
                      controller: search,
                      onChanged: onSearch,
                      textInputAction: TextInputAction.search,
                      onSubmitted: onSearch,
                      decoration: const InputDecoration(
                        prefixIcon: Icon(Icons.search, size: 19, color: muted),
                        hintText: '搜索名称、编号或发起人',
                        hintStyle: TextStyle(fontSize: 13),
                        isDense: true,
                      ),
                    ),
                  ),
                  const SizedBox(width: 7),
                  RoundAction(
                    icon: Icons.filter_alt_outlined,
                    label: '筛选审批状态',
                    active: status.isNotEmpty,
                    onPressed: () => _showFilters(context),
                  ),
                ],
              ),
              const SizedBox(height: 15),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(
                    [
                      const {
                            'pending': '待我审批的',
                            'mine': '我发起的',
                            'processed': '我已处理的',
                            'cc': '抄送我的',
                            'history': '历史记录',
                          }[activeView] ??
                          '',
                      if (status.isNotEmpty) model.statuses[status] ?? status,
                    ].join(' · '),
                    style: const TextStyle(color: muted, fontSize: 12),
                  ),
                  Text(
                    loading ? '更新中…' : '${results.length} 项',
                    style: const TextStyle(color: muted, fontSize: 12),
                  ),
                ],
              ),
              const SizedBox(height: 11),
              if (error != null)
                ErrorCard(error!, retry: refresh)
              else if (loading)
                const Busy()
              else if (results.isEmpty)
                EmptyPanel(
                  search.text.isNotEmpty || status.isNotEmpty
                      ? '没有符合条件的审批'
                      : '暂无审批记录',
                )
              else
                Panel(
                  color: surface,
                  radius: 20,
                  child: Column(
                    children: [
                      for (final (index, item) in results.indexed) ...[
                        if (index > 0) const Divider(height: 1, color: line),
                        ApprovalRow(
                          item: item,
                          onTap: () => openApproval(model.text(item['id'])),
                        ),
                      ],
                    ],
                  ),
                ),
            ], onRefresh: refresh),
          ),
        ],
      ),
    );
  }
}
