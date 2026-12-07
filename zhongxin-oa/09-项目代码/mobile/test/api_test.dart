import 'package:flutter_test/flutter_test.dart';
import 'package:oai_mobile/api.dart';

void main() {
  test('requests retain the configured API path prefix', () {
    for (final origin in [
      'https://oa.example.com/oai',
      'https://oa.example.com/oai/',
    ]) {
      final api = OaiApi(origin: Uri.parse(origin));
      expect(
        api.uri('/auth/password'),
        Uri.parse('https://oa.example.com/oai/api/v1/auth/password'),
      );
      expect(
        api.uri(api.customer('test name', '/files'), {'view': 'mine'}),
        Uri.parse(
          'https://oa.example.com/oai/api/v1/customers/test%20name/files?view=mine',
        ),
      );
    }
  });

  test('requests keep the configured host when the prefix has two slashes', () {
    final api = OaiApi(origin: Uri.parse('https://oa.example.com//oai%20demo'));
    expect(
      api.uri('/me'),
      Uri.parse('https://oa.example.com//oai%20demo/api/v1/me'),
    );
  });

  test('requests also support a root API origin', () {
    final api = OaiApi(origin: Uri.parse('https://oa.example.com/'));
    expect(api.uri('/me'), Uri.parse('https://oa.example.com/api/v1/me'));
  });
}
