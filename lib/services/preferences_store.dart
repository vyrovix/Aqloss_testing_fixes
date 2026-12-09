import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:path/path.dart' as p;

import 'linux_paths.dart';

/// JSON-backed preferences for the Linux-only host.
///
/// The file and key prefix intentionally match the former
/// shared_preferences_linux store, preserving existing user settings while
/// removing its native plugin registration requirement.
class AqlossPreferences {
  AqlossPreferences._(this._values, this._file);

  static const String _prefix = 'flutter.';

  static AqlossPreferences? _instance;
  static Future<AqlossPreferences>? _loading;

  final Map<String, Object> _values;
  final File? _file;
  Future<void> _writeTail = Future<void>.value();

  static Future<AqlossPreferences> getInstance() {
    final current = _instance;
    if (current != null) return Future.value(current);
    return _loading ??= _load()
        .then((preferences) {
          _instance = preferences;
          return preferences;
        })
        .whenComplete(() => _loading = null);
  }

  static Future<AqlossPreferences> _load() async {
    final directory = await AqlossPaths.applicationSupportDirectory();
    final file = File(p.join(directory.path, 'shared_preferences.json'));
    final values = <String, Object>{};

    if (await file.exists()) {
      try {
        final decoded = jsonDecode(await file.readAsString());
        if (decoded is Map<String, dynamic>) {
          for (final entry in decoded.entries) {
            if (!entry.key.startsWith(_prefix)) continue;
            final value = _supportedValue(entry.value);
            if (value != null) {
              values[entry.key.substring(_prefix.length)] = value;
            }
          }
        }
      } on FormatException {
        // Keep a malformed preferences file untouched until the first write.
        // This avoids destroying user data merely because it could not parse.
      } on FileSystemException {
        // Start with defaults when the preferences file is temporarily unreadable.
      }
    }

    return AqlossPreferences._(values, file);
  }

  /// In-memory initialization used by widget tests.
  static void setMockInitialValues(Map<String, Object> values) {
    _loading = null;
    _instance = AqlossPreferences._(
      Map<String, Object>.fromEntries(
        values.entries.map(
          (entry) => MapEntry(entry.key, _copyValue(entry.value)),
        ),
      ),
      null,
    );
  }

  static Object? _supportedValue(Object? value) {
    if (value is String || value is bool || value is int || value is double) {
      return value;
    }
    if (value is List && value.every((item) => item is String)) {
      return List<String>.from(value);
    }
    return null;
  }

  static Object _copyValue(Object value) =>
      value is List<String> ? List<String>.from(value) : value;

  String? getString(String key) =>
      _values[key] is String ? _values[key] as String : null;
  bool? getBool(String key) =>
      _values[key] is bool ? _values[key] as bool : null;
  int? getInt(String key) => _values[key] is int ? _values[key] as int : null;
  double? getDouble(String key) =>
      _values[key] is double ? _values[key] as double : null;

  List<String>? getStringList(String key) {
    final value = _values[key];
    return value is List<String> ? List<String>.from(value) : null;
  }

  Future<bool> setString(String key, String value) => _set(key, value);
  Future<bool> setBool(String key, bool value) => _set(key, value);
  Future<bool> setInt(String key, int value) => _set(key, value);
  Future<bool> setDouble(String key, double value) => _set(key, value);
  Future<bool> setStringList(String key, List<String> value) =>
      _set(key, List<String>.from(value));

  Future<bool> _set(String key, Object value) async {
    _values[key] = _copyValue(value);
    await _persist();
    return true;
  }

  Future<bool> remove(String key) async {
    _values.remove(key);
    await _persist();
    return true;
  }

  Future<bool> clear() async {
    _values.clear();
    await _persist();
    return true;
  }

  Future<void> reload() async {
    final file = _file;
    if (file == null || !await file.exists()) return;

    final decoded = jsonDecode(await file.readAsString());
    if (decoded is! Map<String, dynamic>) return;

    _values.clear();
    for (final entry in decoded.entries) {
      if (!entry.key.startsWith(_prefix)) continue;
      final value = _supportedValue(entry.value);
      if (value != null) _values[entry.key.substring(_prefix.length)] = value;
    }
  }

  Future<void> _persist() async {
    final file = _file;
    if (file == null) return;

    final snapshot = <String, Object>{
      for (final entry in _values.entries)
        '$_prefix${entry.key}': _copyValue(entry.value),
    };
    final encoded = jsonEncode(snapshot);
    final nextWrite = _writeTail.then((_) async {
      await file.parent.create(recursive: true);
      final temporary = File('${file.path}.tmp');
      await temporary.writeAsString(encoded, flush: true);
      await temporary.rename(file.path);
    });

    // Keep later writes alive even when one disk operation fails, while still
    // reporting the current operation's failure to its caller.
    _writeTail = nextWrite.then<void>(
      (_) {},
      onError: (Object _, StackTrace __) {},
    );
    await nextWrite;
  }
}
