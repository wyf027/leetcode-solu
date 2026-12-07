import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import 'account.dart';
import 'api.dart';
import 'approval.dart';
import 'auth.dart';
import 'inbox.dart';
import 'model.dart' as model;
import 'notices.dart';
import 'push.dart';
import 'ui.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const OaiMobile());
}

class OaiMobile extends StatelessWidget {
  const OaiMobile({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
    title: '中信 OA',
    debugShowCheckedModeBanner: false,
    locale: const Locale('zh', 'CN'),
    supportedLocales: const [Locale('zh', 'CN'), Locale('en')],
    localizationsDelegates: GlobalMaterialLocalizations.delegates,
    theme: oaiTheme(),
    home: const _Workspace(),
  );
}

class _Workspace extends StatefulWidget {
  const _Workspace();
  @override
  State<_Workspace> createState() => _WorkspaceState();
}

class _WorkspaceState extends State<_Workspace> with WidgetsBindingObserver {
  final _api = OaiApi();
  final _push = MobilePush();
  final _search = TextEditingController();
  final _scaffold = GlobalKey<ScaffoldMessengerState>();
  late final StreamSubscription<model.Json> _pushOpen;
  late final StreamSubscription<void> _pushArrival;
  late final StreamSubscription<String> _pushTokens;
  Timer? _searchTimer;
  Timer? _poll;
  model.Json? _profile;
  final _knownCustomerNames = <String, String>{};
  List<model.Json> _demos = [];
  String _customerId = '';
  int _generation = 0;
  int _inboxRequest = 0;
  int _detailRequest = 0;
  int _workbenchRequest = 0;
  int _tab = 0;
  String _page = '';
  String _returnPage = '';
  String _view = 'pending';
  String _status = '';
  List<model.Json> _flows = [];
  List<model.Json> _pending = [];
  int _pendingCount = 0;
  List<model.Json> _recent = [];
  List<model.Json> _inbox = [];
  List<model.Json> _notifications = [];
  List<model.Json> _members = [];
  model.Json _counts = {};
  model.Json? _selectedFlow;
  model.Json? _detail;
  model.Json? _pushIntent;
  String _detailId = '';
  bool _startup = true;
  bool _switching = false;
  bool _locking = false;
  bool _homeBusy = false;
  bool _inboxBusy = false;
  bool _membersBusy = false;
  bool _noticesBusy = false;
  bool _choosing = false;
  String? _startupError;
  String? _homeError;
  String? _inboxError;
  String? _membersError;
  String? _detailError;

  model.Json get _user => model.object(_profile?['user']);
  List<model.Json> get _customers => model.objects(_profile?['customers']);
  String get _customerName => _knownCustomerNames[_customerId] ?? _customerId;
  bool get _changeRequired => _user['mustChangePassword'] == true;
  bool get _hasScope =>
      _profile != null && !_changeRequired && _customerId.isNotEmpty;
  bool get _unread => _notifications.any((item) => item['read'] != true);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _pushOpen = _push.opened.listen((intent) {
      _pushIntent = intent;
      unawaited(_routePush());
    });
    _pushArrival = _push.arrived.listen((_) => _refreshLive());
    _pushTokens = _push.tokens.listen(
      (token) => unawaited(_registerDevice(token)),
    );
    unawaited(_push.start());
    if (kIsWeb) unawaited(_loadDemoAccounts());
    unawaited(_restore());
    _poll = Timer.periodic(const Duration(seconds: 30), (_) {
      if (_hasScope &&
          WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
        _refreshLive();
      }
    });
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _poll?.cancel();
    _searchTimer?.cancel();
    _search.dispose();
    unawaited(_pushOpen.cancel());
    unawaited(_pushArrival.cancel());
    unawaited(_pushTokens.cancel());
    _push.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) unawaited(_recheckSession());
  }

  Future<void> _recheckSession() async {
    if (_profile == null || _switching) return;
    final generation = _generation;
    try {
      final profile = await _api.get('/me');
      if (!mounted || generation != _generation || _switching) return;
      final nextUser = model.object(profile['user']);
      if (nextUser['id'] != _user['id'] ||
          nextUser['mustChangePassword'] != _user['mustChangePassword']) {
        Navigator.of(context).popUntil((route) => route.isFirst);
        await _applyProfile(profile);
      } else {
        setState(() => _profile = profile);
        _refreshLive();
      }
    } on ApiError catch (error) {
      if (!mounted ||
          generation != _generation ||
          _switching ||
          error.status != 401) {
        return;
      }
      Navigator.of(context).popUntil((route) => route.isFirst);
      _clearProfile();
      _toast('会话已结束，请重新登录');
      await _api.clearLocalSession();
    } catch (_) {
      // Retry after returning online.
    }
  }

  void _refreshLive() {
    if (!_hasScope) return;
    unawaited(_refreshNotifications());
    if (_tab == 0 && _page.isEmpty) unawaited(_refreshHome(silent: true));
    if (_tab == 1 && _page.isEmpty && _view == 'pending') {
      unawaited(_loadInbox(silent: true));
    }
  }

  void _toast(String message) => _scaffold.currentState
    ?..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(content: Text(message)));

  bool _isCurrent(int generation) => mounted && generation == _generation;

  String _customerPath(String path) => _api.customer(_customerId, path);

  Future<void> _loadDemoAccounts() async {
    try {
      final response = await _api.get('/auth/demo-accounts');
      if (!mounted) return;
      final demos = model.objects(response['items']);
      setState(() {
        _demos = demos;
        for (final account in demos) {
          final id = model.text(account['customerId']);
          final name = model.text(account['customerName']);
          if (id.isNotEmpty && name.isNotEmpty) _knownCustomerNames[id] = name;
        }
      });
    } catch (_) {
      // The production API omits the demonstration directory.
    }
  }

  Future<void> _restore() async {
    final generation = _generation;
    try {
      await _api.restore();
      final profile = await _api.get('/me');
      if (_isCurrent(generation)) await _applyProfile(profile);
    } catch (error) {
      if (_isCurrent(generation) &&
          (error is! ApiError || error.status != 401)) {
        setState(() => _startupError = errorMessage(error));
      }
    } finally {
      if (mounted) setState(() => _startup = false);
    }
  }

  Future<void> _applyProfile(model.Json profile) async {
    final previousCustomer = _customerId;
    final previousApproval = _detailId;
    final previousFlow = model.text(_selectedFlow?['key']);
    final nextUser = model.object(profile['user']);
    final customers = model.objects(profile['customers']);
    final ids = customers.map((customer) => model.text(customer['id'])).toSet();
    final own = model.text(nextUser['customerId']);
    final nextCustomer = ids.contains(previousCustomer)
        ? previousCustomer
        : ids.contains(own)
        ? own
        : ids.firstOrNull ?? own;

    setState(() {
      _generation++;
      _profile = profile;
      _startupError = null;
      _startup = false;
      _customerId = nextCustomer;
      for (final customer in customers) {
        _knownCustomerNames[model.text(customer['id'])] = model.text(
          customer['name'],
        );
      }
      _clearContent();
    });
    if (!_hasScope) return;

    final generation = _generation;
    if (_page == 'detail' &&
        previousApproval.isNotEmpty &&
        previousCustomer == nextCustomer) {
      _detailId = previousApproval;
      unawaited(_loadDetail(previousApproval, fallBack: true));
    } else if (_page == 'detail') {
      _back();
    }
    if (_page == 'draft') {
      if (previousFlow.isNotEmpty) {
        try {
          final flows = model.objects(
            (await _api.get(_customerPath('/flows')))['items'],
          );
          if (!_isCurrent(generation)) return;
          final available = flows
              .where(
                (flow) =>
                    flow['key'] == previousFlow &&
                    model.flowUnavailable(flow) == null,
              )
              .firstOrNull;
          if (available != null) {
            setState(() => _selectedFlow = available);
          } else {
            _back();
          }
        } catch (_) {
          if (_isCurrent(generation)) _back();
        }
      } else {
        _back();
      }
    }
    if (!_isCurrent(generation)) return;
    unawaited(_refreshHome());
    unawaited(_refreshNotifications());
    if (_tab == 1) unawaited(_loadInbox());
    if (_page == 'members') unawaited(_loadMembers());
    if (_page != 'detail') unawaited(_routePush());
    unawaited(_registerDevice());
  }

  void _clearContent() {
    _searchTimer?.cancel();
    _flows = [];
    _pending = [];
    _pendingCount = 0;
    _recent = [];
    _inbox = [];
    _notifications = [];
    _members = [];
    _counts = {};
    _selectedFlow = null;
    _detail = null;
    _detailId = '';
    _homeError = null;
    _inboxError = null;
    _membersError = null;
    _detailError = null;
    _inboxBusy = false;
    _homeBusy = false;
    _membersBusy = false;
    _noticesBusy = false;
    _choosing = false;
  }

  Future<void> _registerDevice([String? refreshed]) async {
    if (!_hasScope) return;
    final generation = _generation;
    final platform = _push.platform;
    if (platform == null) return;
    final token = refreshed ?? await _push.token();
    if (!_isCurrent(generation) || token == null || !_hasScope) return;
    try {
      await _api.post(_customerPath('/devices'), {
        'token': token,
        'platform': platform,
      });
    } catch (_) {
      // In-app notifications remain available when device registration is unavailable.
    }
  }

  Future<void> _routePush() async {
    final intent = _pushIntent;
    if (!_hasScope || intent == null) return;
    _pushIntent = null;
    final approvalId = model.text(intent['approvalId']);
    if (approvalId.isEmpty) return;
    final intentCustomer = model.text(intent['customerId']);
    if (intentCustomer.isNotEmpty && intentCustomer != _customerId) {
      if (!_customers.any((customer) => customer['id'] == intentCustomer)) {
        _toast('当前账号无权查看此审批');
        return;
      }
      _selectCustomer(intentCustomer);
    }
    await _openApproval(approvalId, fallBack: true);
    final noticeId = model.text(intent['notificationId']);
    if (noticeId.isNotEmpty) unawaited(_markRead({'id': noticeId}));
  }

  Future<void> _refreshHome({bool silent = false}) async {
    if (!_hasScope) return;
    final generation = _generation;
    final request = ++_workbenchRequest;
    if (!silent) setState(() => _homeBusy = true);
    final flowPath = _customerPath('/flows');
    final approvals = _customerPath('/approvals');
    try {
      final result = await Future.wait([
        _api.get(flowPath),
        _api.get(approvals, query: {'view': 'pending', 'pageSize': '3'}),
        _api.get(approvals, query: {'view': 'mine', 'pageSize': '2'}),
      ]);
      if (!_isCurrent(generation) || request != _workbenchRequest) return;
      setState(() {
        _flows = model.objects(result[0]['items']);
        _pending = model.objects(result[1]['items']);
        _pendingCount =
            (result[1]['total'] as num?)?.toInt() ?? _pending.length;
        _recent = model.objects(result[2]['items']);
        _homeError = null;
      });
    } catch (error) {
      if (_isCurrent(generation) && request == _workbenchRequest && !silent) {
        setState(() => _homeError = errorMessage(error));
      }
    } finally {
      if (_isCurrent(generation) && request == _workbenchRequest) {
        setState(() => _homeBusy = false);
      }
    }
  }

  Future<void> _loadInbox({bool silent = false}) async {
    if (!_hasScope) return;
    final generation = _generation;
    final request = ++_inboxRequest;
    final path = _customerPath('/approvals');
    final search = _search.text.trim();
    final query = <String, String>{
      'view': _view,
      'pageSize': '100',
      if (search.isNotEmpty) 'search': search,
    };
    if (!silent) {
      setState(() {
        _inboxBusy = true;
        _inboxError = null;
      });
    }
    try {
      final first = await _api.get(path, query: query);
      if (!_isCurrent(generation) || request != _inboxRequest) return;
      final items = model.objects(first['items']);
      final total = (first['total'] as num?)?.toInt() ?? items.length;
      final pageCount = (total / 100).ceil();
      for (var page = 2; page <= pageCount; page++) {
        final next = await _api.get(path, query: {...query, 'page': '$page'});
        if (!_isCurrent(generation) || request != _inboxRequest) return;
        items.addAll(model.objects(next['items']));
      }
      setState(() {
        _inbox = items;
        _counts = model.object(first['counts']);
        _inboxError = null;
      });
    } catch (error) {
      if (_isCurrent(generation) && request == _inboxRequest && !silent) {
        setState(() => _inboxError = errorMessage(error));
      }
    } finally {
      if (_isCurrent(generation) && request == _inboxRequest) {
        setState(() => _inboxBusy = false);
      }
    }
  }

  Future<void> _refreshNotifications() async {
    if (!_hasScope) return;
    final generation = _generation;
    try {
      final response = await _api.get(_customerPath('/notifications'));
      if (_isCurrent(generation)) {
        setState(() => _notifications = model.objects(response['items']));
      }
    } catch (_) {
      // Opening the notification center presents a fresh request error when necessary.
    }
  }

  Future<void> _openNotices() async {
    if (!_hasScope || _noticesBusy) return;
    final generation = _generation;
    _noticesBusy = true;
    String? message;
    try {
      final response = await _api.get(_customerPath('/notifications'));
      if (!_isCurrent(generation)) return;
      setState(() => _notifications = model.objects(response['items']));
    } catch (error) {
      message = errorMessage(error);
    }
    if (!mounted || generation != _generation) return;
    await showNotices(
      context: context,
      notices: _notifications,
      markRead: _markRead,
      error: message,
      openApproval: (id) => unawaited(_openApproval(id)),
    );
    if (_isCurrent(generation)) _noticesBusy = false;
  }

  Future<bool> _markRead(model.Json notice) async {
    if (notice['read'] == true) return true;
    final generation = _generation;
    final id = model.text(notice['id']);
    if (!_hasScope || id.isEmpty) return false;
    try {
      await _api.post(
        _customerPath('/notifications/${Uri.encodeComponent(id)}/read'),
      );
      if (!_isCurrent(generation)) return false;
      setState(() {
        for (final item in _notifications.where((item) => item['id'] == id)) {
          item['read'] = true;
        }
      });
      return true;
    } catch (error) {
      if (_isCurrent(generation)) _toast(errorMessage(error));
      return false;
    }
  }

  void _openInbox(String view) {
    _search.clear();
    setState(() {
      _tab = 1;
      _page = '';
      _view = view;
      _status = '';
    });
    unawaited(_loadInbox());
  }

  void _changeTab(int index) {
    if (index == _tab && _page.isEmpty) return;
    setState(() {
      _tab = index;
      _page = '';
      _returnPage = '';
      _detailId = '';
    });
    if (index == 0) unawaited(_refreshHome(silent: true));
    if (index == 1) unawaited(_loadInbox());
  }

  void _searchChanged(String _) {
    _searchTimer?.cancel();
    _inboxRequest++;
    setState(() => _inboxBusy = true);
    _searchTimer = Timer(
      const Duration(milliseconds: 300),
      () => unawaited(_loadInbox()),
    );
  }

  Future<void> _openApproval(String id, {bool fallBack = false}) async {
    if (!_hasScope || id.isEmpty) return;
    setState(() {
      if (_page != 'detail') _returnPage = _page;
      _page = 'detail';
      _detailId = id;
      _detail = null;
      _detailError = null;
    });
    await _loadDetail(id, fallBack: fallBack);
  }

  Future<void> _loadDetail(String id, {bool fallBack = false}) async {
    final generation = _generation;
    final request = ++_detailRequest;
    try {
      final response = await _api.get(
        _customerPath('/approvals/${Uri.encodeComponent(id)}'),
      );
      if (_isCurrent(generation) &&
          request == _detailRequest &&
          _page == 'detail') {
        setState(() {
          _detail = response;
          _detailError = null;
        });
      }
    } catch (error) {
      if (!_isCurrent(generation) ||
          request != _detailRequest ||
          _page != 'detail') {
        return;
      }
      if (fallBack &&
          error is ApiError &&
          (error.status == 403 || error.status == 404)) {
        _back();
        _toast('当前账号无权查看此审批');
      } else {
        setState(() => _detailError = errorMessage(error));
      }
    }
  }

  Future<void> _chooseFlow() async {
    if (_choosing || !_hasScope) return;
    final generation = _generation;
    _choosing = true;
    try {
      final refreshed = model.objects(
        (await _api.get(_customerPath('/flows')))['items'],
      );
      if (!mounted || generation != _generation) return;
      setState(() => _flows = refreshed);
      final flow = await chooseWorkflow(context, refreshed);
      if (_isCurrent(generation) && flow != null) _beginFlow(flow);
    } catch (error) {
      if (_isCurrent(generation)) _toast(errorMessage(error));
    } finally {
      if (_isCurrent(generation)) _choosing = false;
    }
  }

  void _beginFlow(model.Json flow) {
    if (model.flowUnavailable(flow) != null) return;
    setState(() {
      _returnPage = _page;
      _page = 'draft';
      _selectedFlow = flow;
    });
  }

  void _submitted(model.Json record) {
    _search.clear();
    setState(() {
      _tab = 1;
      _view = 'mine';
      _status = '';
      _returnPage = '';
      _page = 'detail';
      _detailId = model.text(record['id']);
      _detail = record;
    });
    unawaited(_loadInbox());
    unawaited(_refreshHome(silent: true));
  }

  void _detailUpdated(model.Json detail) {
    if (detail['id'] != _detailId) return;
    setState(() => _detail = detail);
    unawaited(_loadInbox(silent: true));
    unawaited(_refreshHome(silent: true));
  }

  void _back() {
    setState(() {
      _page = _returnPage;
      _returnPage = '';
      _detailId = '';
      _detail = null;
      _detailError = null;
      if (_page != 'draft') _selectedFlow = null;
    });
  }

  void _openAccount(String page) {
    setState(() {
      _page = page;
      _returnPage = '';
    });
    if (page == 'members') unawaited(_loadMembers());
  }

  Future<void> _loadMembers() async {
    if (!_hasScope) return;
    final generation = _generation;
    setState(() {
      _membersBusy = true;
      _membersError = null;
    });
    try {
      final result = await _api.get(_customerPath('/members'));
      if (_isCurrent(generation)) {
        setState(() => _members = model.objects(result['items']));
      }
    } catch (error) {
      if (_isCurrent(generation)) {
        setState(() => _membersError = errorMessage(error));
      }
    } finally {
      if (_isCurrent(generation)) setState(() => _membersBusy = false);
    }
  }

  void _selectCustomer(String id) {
    if (id == _customerId) return;
    setState(() {
      _generation++;
      _customerId = id;
      _page = '';
      _returnPage = '';
      _clearContent();
    });
    unawaited(_refreshHome());
    unawaited(_refreshNotifications());
    if (_tab == 1) unawaited(_loadInbox());
    unawaited(_registerDevice());
  }

  Future<void> _switchCustomer() async {
    final next = await showDialog<String>(
      context: context,
      builder: (context) => SimpleDialog(
        title: const Text('切换客户'),
        children: [
          for (final customer in _customers)
            SimpleDialogOption(
              onPressed: () =>
                  Navigator.pop(context, model.text(customer['id'])),
              child: Text(model.text(customer['name'])),
            ),
        ],
      ),
    );
    if (mounted && next != null) _selectCustomer(next);
  }

  String _demoCustomer(model.Json account) {
    final id = model.text(account['customerId']);
    if (id.isEmpty) return '总部';
    return _knownCustomerNames[id] ??
        const {'beijing': '中信北京', 'shanghai': '中信上海'}[id] ??
        id;
  }

  Future<void> _chooseIdentity() async {
    if (_switching || _demos.isEmpty) return;
    final selection = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('切换演示身份'),
        content: SizedBox(
          width: 350,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                for (final account in _demos)
                  ListTile(
                    contentPadding: EdgeInsets.zero,
                    leading: accountAvatar(account['name'], radius: 18),
                    title: Text(model.text(account['name'])),
                    subtitle: Text(
                      '${model.text(account['username'])} · ${_demoCustomer(account)}',
                    ),
                    trailing: account['username'] == _user['username']
                        ? const Icon(Icons.check, color: brand)
                        : null,
                    onTap: () =>
                        Navigator.pop(context, model.text(account['username'])),
                  ),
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
    if (!mounted || selection == null || _switching) return;
    setState(() => _switching = true);
    try {
      final profile = await _api.login('demo', {'username': selection});
      if (mounted) await _applyProfile(profile);
    } catch (error) {
      if (mounted) _toast(errorMessage(error));
    } finally {
      if (mounted) setState(() => _switching = false);
    }
  }

  Future<void> _logout() async {
    if (_switching) return;
    setState(() => _switching = true);
    try {
      await _api.logout();
      unawaited(_push.clearToken());
      if (!mounted) return;
      _pushIntent = null;
      _clearProfile();
    } catch (error) {
      if (mounted) _toast(errorMessage(error));
    } finally {
      if (mounted) setState(() => _switching = false);
    }
  }

  void _clearProfile() {
    _search.clear();
    setState(() {
      _generation++;
      _profile = null;
      _customerId = '';
      _page = '';
      _returnPage = '';
      _tab = 0;
      _view = 'pending';
      _status = '';
      _clearContent();
    });
  }

  Future<void> _openManagement() async {
    try {
      final uri = Uri.base.resolve('/');
      if (!await launchUrl(uri, webOnlyWindowName: '_self')) _toast('无法打开管理端');
    } catch (error) {
      if (mounted) _toast(errorMessage(error));
    }
  }

  void _toggleLock(bool locked) {
    setState(() {
      _locking = locked;
      if (!locked) {
        _tab = 0;
        _page = '';
        _returnPage = '';
      }
    });
    if (!locked) _refreshLive();
  }

  Widget _screen() {
    if (_locking) {
      return LockPreview(
        notice: _notifications.firstOrNull,
        unlock: () => _toggleLock(false),
      );
    }
    if (_startup) return const Busy();
    if (_profile == null || _changeRequired) {
      return Column(
        children: [
          if (_startupError != null)
            Padding(
              padding: const EdgeInsets.all(12),
              child: ErrorCard(_startupError!, retry: _restore),
            ),
          Expanded(
            child: LoginPage(
              key: ValueKey('auth-${_changeRequired ? _user['id'] : 'login'}'),
              api: _api,
              onLogin: _applyProfile,
              changeRequired: _changeRequired,
            ),
          ),
          if (_changeRequired)
            TextButton(onPressed: _logout, child: const Text('退出登录')),
        ],
      );
    }
    if (_customerId.isEmpty) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Text('当前账号暂无可访问的客户'),
            TextButton(onPressed: _logout, child: const Text('退出登录')),
          ],
        ),
      );
    }
    if (_page == 'draft') {
      final flow = _selectedFlow;
      return flow == null
          ? const Busy()
          : DraftPage(
              key: ValueKey('$_generation/${flow['id']}'),
              api: _api,
              customerId: _customerId,
              flow: flow,
              back: _back,
              onSubmitted: _submitted,
            );
    }
    if (_page == 'detail') {
      final detail = _detail;
      if (detail == null) {
        return Column(
          children: [
            SubpageHeader('审批详情', back: _back),
            if (_detailError != null)
              Padding(
                padding: const EdgeInsets.all(14),
                child: ErrorCard(
                  _detailError!,
                  retry: () => _loadDetail(_detailId),
                ),
              )
            else
              const Busy(),
          ],
        );
      }
      return ApprovalDetail(
        key: ValueKey('$_generation/${detail['id']}'),
        api: _api,
        customerId: _customerId,
        ownId: model.text(_user['id']),
        record: detail,
        back: _back,
        updated: _detailUpdated,
      );
    }
    if (_page == 'account') return AccountInfo(user: _user, back: _back);
    if (_page == 'members') {
      return CustomerMembers(
        members: _members,
        ownId: model.text(_user['id']),
        back: _back,
        refresh: _loadMembers,
        loading: _membersBusy,
        error: _membersError,
      );
    }
    if (_page == 'seals') {
      return MySeals(
        key: ValueKey('seals-$_generation'),
        api: _api,
        customerId: _customerId,
        user: _user,
        back: _back,
      );
    }
    return switch (_tab) {
      1 => ApprovalInbox(
        activeView: _view,
        onView: (view) {
          setState(() => _view = view);
          unawaited(_loadInbox());
        },
        items: _inbox,
        counts: _counts,
        search: _search,
        onSearch: _searchChanged,
        status: _status,
        onStatus: (status) => setState(() => _status = status),
        onStart: _chooseFlow,
        onNotifications: _openNotices,
        openApproval: _openApproval,
        refresh: _loadInbox,
        loading: _inboxBusy,
        unread: _unread,
        error: _inboxError,
      ),
      2 => AccountHome(
        user: _user,
        customer: _customerName,
        open: _openAccount,
        logout: _logout,
        switchCustomer: _customers.length > 1 ? _switchCustomer : null,
      ),
      _ => Workbench(
        customer: _customerName,
        user: model.text(_user['name']),
        pending: _pending,
        pendingCount: _pendingCount,
        recent: _recent,
        flows: _flows,
        unread: _unread,
        openInbox: _openInbox,
        openNotifications: _openNotices,
        chooseFlow: _chooseFlow,
        beginFlow: _beginFlow,
        openApproval: _openApproval,
        refresh: _refreshHome,
        error: _homeError,
        loading: _homeBusy,
      ),
    };
  }

  Widget _nav() => Material(
    color: Colors.white,
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const Divider(height: 1),
        Row(
          children: [
            for (final (index, tab) in const [
              ('工作台', Icons.home_outlined, Icons.home_filled),
              ('审批', Icons.assignment_outlined, Icons.assignment),
              ('我的', Icons.person_outline, Icons.person),
            ].indexed)
              Expanded(
                child: Semantics(
                  selected: _tab == index,
                  button: true,
                  child: InkWell(
                    onTap: () => _changeTab(index),
                    child: SizedBox(
                      height: 54,
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          Icon(
                            _tab == index ? tab.$3 : tab.$2,
                            size: 22,
                            color: _tab == index
                                ? darkRed
                                : const Color(0xff63756c),
                          ),
                          const SizedBox(height: 3),
                          Text(
                            tab.$1,
                            style: TextStyle(
                              fontSize: 11,
                              fontWeight: _tab == index
                                  ? FontWeight.w700
                                  : FontWeight.w500,
                              color: _tab == index ? darkRed : muted,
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
      ],
    ),
  );

  Widget _insidePhone({required bool framed}) {
    final now = TimeOfDay.now();
    final statusTime =
        '${now.hour.toString().padLeft(2, '0')}:${now.minute.toString().padLeft(2, '0')}';
    return Material(
      color: surface,
      child: Column(
        children: [
          if (framed && !_locking)
            Padding(
              padding: const EdgeInsets.fromLTRB(21, 8, 20, 4),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      statusTime,
                      style: const TextStyle(
                        color: darkRed,
                        fontWeight: FontWeight.w700,
                        fontSize: 12,
                      ),
                    ),
                  ),
                  const Icon(
                    Icons.signal_cellular_alt,
                    size: 14,
                    color: darkRed,
                  ),
                  const SizedBox(width: 4),
                  const Icon(Icons.wifi, size: 14, color: darkRed),
                  const SizedBox(width: 4),
                  const Icon(Icons.battery_full, size: 15, color: darkRed),
                ],
              ),
            ),
          Expanded(child: _screen()),
          if (_hasScope && !_locking) _nav(),
        ],
      ),
    );
  }

  List<Widget> _controls() => [
    if (_demos.isNotEmpty)
      TextButton.icon(
        onPressed: _switching ? null : _chooseIdentity,
        style: TextButton.styleFrom(
          alignment: Alignment.centerLeft,
          foregroundColor: darkRed,
        ),
        icon: const Icon(Icons.swap_horiz, size: 17),
        label: Text(_switching ? '正在切换…' : '切换演示身份'),
      ),
    if (_demos.isNotEmpty)
      TextButton.icon(
        onPressed: _switching ? null : () => _toggleLock(!_locking),
        style: TextButton.styleFrom(
          alignment: Alignment.centerLeft,
          foregroundColor: darkRed,
        ),
        icon: Icon(
          _locking ? Icons.lock_open_outlined : Icons.lock_outline,
          size: 17,
        ),
        label: Text(_locking ? '退出锁屏预览' : '预览锁屏通知'),
      ),
  ];

  Widget _webFrame() => LayoutBuilder(
    builder: (context, layout) {
      final desktop = layout.maxWidth >= 650;
      final sidebar = layout.maxWidth >= 825;
      return Column(
        children: [
          Material(
            color: Colors.white,
            child: Padding(
              padding: EdgeInsets.symmetric(
                horizontal: desktop ? 27 : 12,
                vertical: 3,
              ),
              child: Row(
                children: [
                  const OaiMark(size: 29),
                  const SizedBox(width: 7),
                  const Expanded(
                    child: Text(
                      '中信 OA',
                      style: TextStyle(
                        fontWeight: FontWeight.w800,
                        color: darkRed,
                      ),
                    ),
                  ),
                  TextButton.icon(
                    onPressed: _openManagement,
                    icon: const Icon(Icons.desktop_windows_outlined, size: 16),
                    label: const Text('切换到管理端'),
                  ),
                ],
              ),
            ),
          ),
          const Divider(height: 1),
          if (!sidebar && _demos.isNotEmpty)
            Material(
              color: Colors.white,
              child: Wrap(
                alignment: WrapAlignment.center,
                children: _controls(),
              ),
            ),
          Expanded(
            child: desktop
                ? Padding(
                    padding: const EdgeInsets.fromLTRB(16, 15, 16, 14),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        if (sidebar)
                          SizedBox(
                            width: 200,
                            child: Padding(
                              padding: const EdgeInsets.only(top: 44),
                              child: Align(
                                alignment: Alignment.topLeft,
                                child: Column(
                                  mainAxisSize: MainAxisSize.min,
                                  crossAxisAlignment:
                                      CrossAxisAlignment.stretch,
                                  children: [
                                    Container(height: 2, color: brand),
                                    const SizedBox(height: 13),
                                    const Row(
                                      children: [
                                        Glyph(Icons.phone_iphone_outlined),
                                        SizedBox(width: 8),
                                        Text(
                                          '移动端预览',
                                          style: TextStyle(
                                            fontWeight: FontWeight.w800,
                                            fontSize: 17,
                                          ),
                                        ),
                                      ],
                                    ),
                                    if (_profile != null) ...[
                                      const SizedBox(height: 17),
                                      const Text(
                                        '当前客户',
                                        style: TextStyle(
                                          color: muted,
                                          fontSize: 12,
                                        ),
                                      ),
                                      Text(
                                        _customerName,
                                        style: const TextStyle(
                                          fontWeight: FontWeight.w700,
                                        ),
                                      ),
                                      const SizedBox(height: 11),
                                      const Text(
                                        '当前身份',
                                        style: TextStyle(
                                          color: muted,
                                          fontSize: 12,
                                        ),
                                      ),
                                      Text(
                                        model.text(_user['name']),
                                        style: const TextStyle(
                                          fontWeight: FontWeight.w700,
                                        ),
                                      ),
                                    ],
                                    if (_demos.isNotEmpty) ...[
                                      const SizedBox(height: 13),
                                      const Divider(),
                                      ..._controls(),
                                    ],
                                  ],
                                ),
                              ),
                            ),
                          ),
                        if (sidebar) const SizedBox(width: 54),
                        Flexible(
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(
                              maxWidth: 386,
                              maxHeight: 800,
                            ),
                            child: DecoratedBox(
                              decoration: BoxDecoration(
                                color: const Color(0xffdedee1),
                                borderRadius: BorderRadius.circular(40),
                                boxShadow: const [
                                  BoxShadow(
                                    color: Color(0x18000000),
                                    blurRadius: 13,
                                    offset: Offset(0, 5),
                                  ),
                                ],
                              ),
                              child: Padding(
                                padding: const EdgeInsets.all(7),
                                child: ClipRRect(
                                  borderRadius: BorderRadius.circular(33),
                                  child: _insidePhone(framed: true),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  )
                : _insidePhone(framed: false),
          ),
        ],
      );
    },
  );

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: _page.isEmpty && !_locking,
    onPopInvokedWithResult: (didPop, _) {
      if (!didPop && _locking) {
        _toggleLock(false);
      } else if (!didPop && _page.isNotEmpty) {
        _back();
      }
    },
    child: ScaffoldMessenger(
      key: _scaffold,
      child: Scaffold(
        body: SafeArea(
          child: kIsWeb ? _webFrame() : _insidePhone(framed: false),
        ),
      ),
    ),
  );
}
