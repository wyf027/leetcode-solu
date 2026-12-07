import 'package:material_ui/material_ui.dart';

import 'model.dart' as model;
import 'ui.dart';

Future<void> showNotices({
  required BuildContext context,
  required List<model.Json> notices,
  required Future<bool> Function(model.Json) markRead,
  required ValueChanged<String> openApproval,
  String? error,
}) => showDialog<void>(
  context: context,
  builder: (context) {
    final items = notices
        .map((notice) => Map<String, dynamic>.of(notice))
        .toList();
    return StatefulBuilder(
      builder: (context, setState) => AlertDialog(
        title: const Text('消息通知'),
        content: SizedBox(
          width: 370,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (error != null)
                  ErrorCard(error)
                else if (items.isEmpty)
                  const EmptyPanel('暂无消息')
                else
                  for (final notice in items) ...[
                    ListTile(
                      dense: true,
                      contentPadding: EdgeInsets.zero,
                      visualDensity: VisualDensity.compact,
                      leading: Glyph(
                        notice['read'] == true
                            ? Icons.notifications_none
                            : Icons.notifications_active_outlined,
                        size: 31,
                      ),
                      title: Text(
                        model.text(notice['title']),
                        style: TextStyle(
                          fontWeight: notice['read'] == true
                              ? FontWeight.w500
                              : FontWeight.w700,
                        ),
                      ),
                      subtitle: Text(
                        [
                          model.text(notice['body']),
                          model.shortDate(notice['createdAt'], time: true),
                        ].where((part) => part.isNotEmpty).join('\n'),
                      ),
                    ),
                    if (model.text(notice['approvalId']).isNotEmpty ||
                        notice['read'] != true)
                      Align(
                        alignment: Alignment.centerRight,
                        child: TextButton(
                          onPressed: () async {
                            final approvalId = model.text(notice['approvalId']);
                            final changed = await markRead(notice);
                            if (!context.mounted) return;
                            if (changed) setState(() => notice['read'] = true);
                            if (approvalId.isNotEmpty) {
                              Navigator.pop(context);
                              openApproval(approvalId);
                            }
                          },
                          child: Text(
                            model.text(notice['approvalId']).isNotEmpty
                                ? '查看审批'
                                : '标记已读',
                          ),
                        ),
                      ),
                    const Divider(height: 1),
                  ],
              ],
            ),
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
  },
);

class LockPreview extends StatelessWidget {
  const LockPreview({super.key, required this.notice, required this.unlock});
  final model.Json? notice;
  final VoidCallback unlock;

  @override
  Widget build(BuildContext context) {
    final clock = TimeOfDay.now();
    final hour = clock.hour.toString().padLeft(2, '0');
    final minute = clock.minute.toString().padLeft(2, '0');
    final today = DateTime.now();
    return Container(
      decoration: const BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Color(0xff4f0e13), Color(0xff741922), Color(0xffa82b35)],
        ),
      ),
      child: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(20, 23, 20, 25),
          child: Column(
            children: [
              const Icon(Icons.lock_outline, color: Colors.white, size: 23),
              const SizedBox(height: 12),
              Text(
                '${today.month}月${today.day}日',
                style: const TextStyle(color: Color(0xfff6dadd), fontSize: 15),
              ),
              Text(
                '$hour:$minute',
                style: const TextStyle(
                  color: Colors.white,
                  fontSize: 66,
                  fontWeight: FontWeight.w600,
                  height: 1.1,
                ),
              ),
              const SizedBox(height: 24),
              Panel(
                color: blush,
                padding: const EdgeInsets.all(13),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Row(
                      children: [
                        Glyph(
                          Icons.apartment_outlined,
                          size: 25,
                          background: darkRed,
                          foreground: Colors.white,
                        ),
                        SizedBox(width: 7),
                        Expanded(
                          child: Text(
                            '中信 OA',
                            style: TextStyle(
                              fontWeight: FontWeight.w700,
                              color: darkRed,
                              fontSize: 12,
                            ),
                          ),
                        ),
                        Text(
                          '现在',
                          style: TextStyle(fontSize: 11, color: muted),
                        ),
                      ],
                    ),
                    const SizedBox(height: 7),
                    Text(
                      notice == null ? '待处理审批' : model.text(notice!['title']),
                      style: const TextStyle(fontWeight: FontWeight.w700),
                    ),
                    Text(
                      notice == null
                          ? '您收到一条新的审批待办'
                          : model.text(notice!['body']),
                      style: const TextStyle(fontSize: 13, color: muted),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 35),
              OutlinedButton.icon(
                onPressed: unlock,
                label: const Text('返回工作台'),
                icon: const Icon(Icons.lock_open_outlined, size: 17),
                style: OutlinedButton.styleFrom(
                  foregroundColor: Colors.white,
                  side: const BorderSide(color: rose),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
