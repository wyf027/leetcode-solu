import 'package:flutter_test/flutter_test.dart';
import 'package:oai_mobile/model.dart';

void main() {
  test(
    'presets remain discoverable and only public enabled flows can start',
    () {
      final choices = flowChoices([
        {
          'id': 'contract',
          'name': '合同审批',
          'preset': true,
          'enabled': true,
          'public': true,
        },
        {
          'id': 'stamp',
          'name': '项目用印',
          'preset': true,
          'enabled': true,
          'public': false,
        },
        {
          'id': 'expense',
          'name': '费用报销',
          'preset': true,
          'enabled': false,
          'public': true,
        },
        {'id': 'custom', 'name': '出差审批', 'enabled': true, 'public': true},
        {'id': 'secret', 'name': '内部审批', 'enabled': true, 'public': false},
      ]);

      expect(choices, hasLength(20));
      expect(choices.first['id'], 'contract');
      expect(flowUnavailable(choices.first), isNull);
      expect(flowUnavailable(choices[1]), '未开放');
      expect(flowUnavailable(choices[2]), '未启用');
      expect(choices.last['id'], 'custom');
      expect(choices.where((flow) => flow['id'] == 'secret'), isEmpty);
    },
  );

  test('phone masking exposes only the first three and last four digits', () {
    expect(maskPhone('13812345678'), '138••••5678');
    expect(maskPhone('+86 138 1234 5678'), '138••••5678');
    expect(maskPhone('123'), '未登记');
  });
}
