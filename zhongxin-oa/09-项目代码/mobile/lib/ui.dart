import 'package:material_ui/material_ui.dart';

import 'model.dart' as model;

const ink = Color(0xff222124);
const muted = Color(0xff5d626d);
const brand = Color(0xffa71927);
const darkRed = Color(0xff611116);
const surface = Color(0xfff6f6f7);
const line = Color(0xffdddde1);
const blush = Color(0xfffaecee);
const rose = Color(0xfff5d7db);
const amber = Color(0xfff7ebd4);
const violet = Color(0xffede7f7);
const green = Color(0xffe8f2eb);

ThemeData oaiTheme() {
  final colors = ColorScheme.fromSeed(seedColor: brand).copyWith(
    primary: brand,
    onPrimary: Colors.white,
    surface: Colors.white,
    onSurface: ink,
    outline: line,
    error: const Color(0xffa21d27),
  );
  final base = ThemeData(
    useMaterial3: true,
    colorScheme: colors,
    scaffoldBackgroundColor: surface,
    dialogTheme: const DialogThemeData(backgroundColor: Colors.white),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: surface,
      contentPadding: const EdgeInsets.symmetric(horizontal: 13, vertical: 12),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(12),
        borderSide: const BorderSide(color: line),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(12),
        borderSide: const BorderSide(color: line),
      ),
    ),
  );
  return base.copyWith(
    textTheme: base.textTheme.apply(
      fontFamilyFallback: const ['Droid Sans Fallback'],
    ),
    primaryTextTheme: base.primaryTextTheme.apply(
      fontFamilyFallback: const ['Droid Sans Fallback'],
    ),
  );
}

class OaiMark extends StatelessWidget {
  const OaiMark({super.key, this.size = 35});
  final double size;

  @override
  Widget build(BuildContext context) => Image.asset(
    'branding/oai-app-icon.png',
    width: size,
    height: size,
    excludeFromSemantics: true,
    fit: BoxFit.contain,
  );
}

class Panel extends StatelessWidget {
  const Panel({
    super.key,
    required this.child,
    this.color = Colors.white,
    this.padding = EdgeInsets.zero,
    this.radius = 16,
  });
  final Widget child;
  final Color color;
  final EdgeInsetsGeometry padding;
  final double radius;
  @override
  Widget build(BuildContext context) => Material(
    color: color,
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(radius),
      side: const BorderSide(color: line),
    ),
    clipBehavior: Clip.antiAlias,
    child: Padding(padding: padding, child: child),
  );
}

class Glyph extends StatelessWidget {
  const Glyph(
    this.icon, {
    super.key,
    this.size = 36,
    this.background = rose,
    this.foreground = brand,
  });
  final IconData icon;
  final double size;
  final Color background;
  final Color foreground;
  @override
  Widget build(BuildContext context) => Container(
    width: size,
    height: size,
    decoration: BoxDecoration(
      color: background,
      borderRadius: BorderRadius.circular(size / 3),
    ),
    child: Icon(icon, color: foreground, size: size * .52),
  );
}

class FlowGlyph extends StatelessWidget {
  const FlowGlyph(this.name, {super.key, this.size = 36});
  final String name;
  final double size;
  @override
  Widget build(BuildContext context) {
    if (RegExp('用印|章').hasMatch(name)) {
      return Glyph(
        Icons.verified_outlined,
        size: size,
        background: amber,
        foreground: const Color(0xff84601f),
      );
    }
    if (RegExp('付款|报销|费用').hasMatch(name)) {
      return Glyph(Icons.account_balance_wallet_outlined, size: size);
    }
    return Glyph(Icons.description_outlined, size: size);
  }
}

class SectionHeader extends StatelessWidget {
  const SectionHeader(this.title, {super.key, this.action, this.onAction});
  final String title;
  final String? action;
  final VoidCallback? onAction;
  @override
  Widget build(BuildContext context) => Row(
    mainAxisAlignment: MainAxisAlignment.spaceBetween,
    children: [
      Text(
        title,
        style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 16),
      ),
      if (action != null)
        TextButton(
          onPressed: onAction,
          style: TextButton.styleFrom(
            foregroundColor: muted,
            visualDensity: VisualDensity.compact,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(action!, style: const TextStyle(fontSize: 12)),
              const Icon(Icons.chevron_right, size: 15),
            ],
          ),
        ),
    ],
  );
}

class EmptyPanel extends StatelessWidget {
  const EmptyPanel(this.title, {super.key, this.description});
  final String title;
  final String? description;
  @override
  Widget build(BuildContext context) => Panel(
    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 24),
    child: Center(
      child: Column(
        children: [
          const Icon(Icons.inbox_outlined, color: muted, size: 25),
          const SizedBox(height: 6),
          Text(title, style: const TextStyle(fontWeight: FontWeight.w600)),
          if (description != null)
            Text(
              description!,
              style: const TextStyle(color: muted, fontSize: 12),
            ),
        ],
      ),
    ),
  );
}

class StatusTag extends StatelessWidget {
  const StatusTag(this.status, {super.key});
  final String status;
  @override
  Widget build(BuildContext context) {
    final (background, foreground) = switch (status) {
      'pending' => (amber, const Color(0xff785716)),
      'approved' => (green, const Color(0xff306040)),
      'rejected' => (blush, brand),
      _ => (surface, muted),
    };
    return Container(
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(6),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 3),
      child: Text(
        model.statuses[status] ?? status,
        style: TextStyle(
          color: foreground,
          fontSize: 10,
          fontWeight: FontWeight.w700,
        ),
      ),
    );
  }
}

class ErrorCard extends StatelessWidget {
  const ErrorCard(this.message, {super.key, this.retry});
  final String message;
  final VoidCallback? retry;
  @override
  Widget build(BuildContext context) => Panel(
    color: blush,
    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
    child: Row(
      children: [
        const Icon(Icons.error_outline, color: brand, size: 18),
        const SizedBox(width: 8),
        Expanded(
          child: Text(message, style: const TextStyle(color: darkRed)),
        ),
        if (retry != null)
          TextButton(onPressed: retry, child: const Text('重试')),
      ],
    ),
  );
}

class Busy extends StatelessWidget {
  const Busy({super.key});
  @override
  Widget build(BuildContext context) => const Center(
    child: Padding(
      padding: EdgeInsets.all(24),
      child: CircularProgressIndicator(strokeWidth: 3),
    ),
  );
}

class SubpageHeader extends StatelessWidget {
  const SubpageHeader(this.title, {super.key, required this.back, this.action});
  final String title;
  final VoidCallback back;
  final Widget? action;
  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
    color: Colors.white,
    child: Row(
      children: [
        IconButton(
          tooltip: '返回',
          onPressed: back,
          icon: const Icon(Icons.arrow_back_ios_new, size: 18),
        ),
        Expanded(
          child: Text(
            title,
            textAlign: TextAlign.center,
            style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700),
          ),
        ),
        action ?? const SizedBox(width: 48),
      ],
    ),
  );
}

class RoundAction extends StatelessWidget {
  const RoundAction({
    super.key,
    required this.icon,
    required this.label,
    required this.onPressed,
    this.active = false,
  });
  final IconData icon;
  final String label;
  final VoidCallback onPressed;
  final bool active;
  @override
  Widget build(BuildContext context) => SizedBox(
    width: 44,
    height: 44,
    child: Stack(
      children: [
        Positioned.fill(
          child: IconButton.outlined(
            tooltip: label,
            onPressed: onPressed,
            icon: Icon(icon, color: active ? brand : muted, size: 19),
            style: IconButton.styleFrom(
              backgroundColor: active ? blush : Colors.white,
              side: BorderSide(color: active ? rose : line),
            ),
          ),
        ),
        if (active)
          const IgnorePointer(
            child: Align(
              alignment: Alignment(.56, -.52),
              child: CircleAvatar(radius: 3, backgroundColor: brand),
            ),
          ),
      ],
    ),
  );
}

Widget pageList(
  List<Widget> children, {
  Future<void> Function()? onRefresh,
  EdgeInsets padding = const EdgeInsets.fromLTRB(17, 15, 17, 24),
}) {
  final scroll = ListView(
    padding: padding,
    physics: const AlwaysScrollableScrollPhysics(),
    children: children,
  );
  return onRefresh == null
      ? scroll
      : RefreshIndicator(onRefresh: onRefresh, child: scroll);
}

Widget accountAvatar(Object? name, {double radius = 20}) => CircleAvatar(
  radius: radius,
  backgroundColor: rose,
  foregroundColor: darkRed,
  child: Text(
    model.initials(name),
    style: TextStyle(fontSize: radius * .65, fontWeight: FontWeight.w700),
  ),
);

String errorMessage(Object error) {
  final raw = error.toString();
  return raw.startsWith('TimeoutException')
      ? '请求超时，请检查网络后重试'
      : raw.replaceFirst(RegExp(r'^Exception: '), '');
}
