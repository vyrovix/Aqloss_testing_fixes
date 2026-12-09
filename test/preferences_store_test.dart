import 'package:aqloss/services/preferences_store.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  setUp(() {
    AqlossPreferences.setMockInitialValues({
      'existing_string': 'kept',
      'existing_list': <String>['one', 'two'],
    });
  });

  test('loads supported value types and preserves list isolation', () async {
    final preferences = await AqlossPreferences.getInstance();

    expect(preferences.getString('existing_string'), 'kept');
    expect(preferences.getStringList('existing_list'), ['one', 'two']);

    final values = preferences.getStringList('existing_list')!;
    values.add('changed');
    expect(preferences.getStringList('existing_list'), ['one', 'two']);
  });

  test('writes and removes preferences', () async {
    final preferences = await AqlossPreferences.getInstance();

    await preferences.setBool('enabled', true);
    await preferences.setInt('count', 3);
    await preferences.setDouble('volume', 0.5);
    await preferences.setString('name', 'Aqloss');
    await preferences.setStringList('folders', ['/music', '/archive']);

    expect(preferences.getBool('enabled'), isTrue);
    expect(preferences.getInt('count'), 3);
    expect(preferences.getDouble('volume'), 0.5);
    expect(preferences.getString('name'), 'Aqloss');
    expect(preferences.getStringList('folders'), ['/music', '/archive']);

    await preferences.remove('enabled');
    expect(preferences.getBool('enabled'), isNull);
  });
}
