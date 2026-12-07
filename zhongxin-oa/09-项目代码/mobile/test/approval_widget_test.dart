import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:oai_mobile/api.dart';
import 'package:oai_mobile/approval.dart';
import 'package:oai_mobile/ui.dart';

Future<void> host(WidgetTester tester, Widget child) => tester.pumpWidget(
  MaterialApp(
    theme: oaiTheme(),
    home: Scaffold(body: child),
  ),
);

void main() {
  testWidgets('a required missing attachment keeps the applicant in the form', (
    tester,
  ) async {
    var submitted = false;
    final api = OaiApi(
      origin: Uri.parse('https://oai.example'),
      client: MockClient((_) async => http.Response('{}', 200)),
    );
    await host(
      tester,
      DraftPage(
        api: api,
        customerId: 'beijing',
        flow: {
          'id': 'contract',
          'version': 1,
          'name': '合同审批',
          'fields': [
            {
              'id': 'evidence',
              'type': 'attachment',
              'label': '业务附件',
              'required': true,
            },
          ],
        },
        back: () {},
        onSubmitted: (_) => submitted = true,
      ),
    );
    await tester.enterText(find.byType(TextFormField), '采购合同');
    await tester.tap(find.widgetWithText(FilledButton, '提交申请'));
    await tester.pumpAndSettle();
    expect(find.text('请上传业务附件'), findsOneWidget);
    expect(find.text('采购合同'), findsOneWidget);
    expect(submitted, isFalse);
  });

  testWidgets('approval sends the displayed pending step and opinion', (
    tester,
  ) async {
    Map<String, dynamic>? body;
    final api = OaiApi(
      origin: Uri.parse('https://oai.example'),
      client: MockClient((request) async {
        expect(
          request.url.path,
          '/api/v1/customers/beijing/approvals/case-1/decision',
        );
        body =
            jsonDecode(utf8.decode(request.bodyBytes)) as Map<String, dynamic>;
        return http.Response('{"id":"case-1","status":"approved"}', 200);
      }),
    );
    await host(
      tester,
      ApprovalDetail(
        api: api,
        customerId: 'beijing',
        ownId: 'employee',
        record: {
          'id': 'case-1',
          'title': '采购合同',
          'status': 'pending',
          'canDecide': true,
          'steps': [
            {'id': 'specific-step', 'status': 'pending', 'label': '合同复核'},
          ],
        },
        back: () {},
        updated: (_) {},
      ),
    );
    await tester.tap(find.widgetWithText(FilledButton, '同意'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), '确认金额');
    await tester.tap(find.widgetWithText(FilledButton, '确认同意'));
    await tester.pumpAndSettle();
    expect(body, {
      'action': 'approve',
      'comment': '确认金额',
      'stepId': 'specific-step',
    });
  });
}
