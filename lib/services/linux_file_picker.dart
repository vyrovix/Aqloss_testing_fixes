import 'package:flutter/services.dart';

/// Native GTK file dialogs exposed by the Rust Linux runner.
class LinuxFilePicker {
  LinuxFilePicker._();

  static const MethodChannel _channel = MethodChannel('aqloss/file_picker');

  static Future<String?> pickFile({
    String title = 'Open file',
    List<String> extensions = const [],
    String? initialDirectory,
  }) => _show(
    'pickFile',
    title: title,
    extensions: extensions,
    initialDirectory: initialDirectory,
  );

  static Future<String?> saveFile({
    String title = 'Save file',
    required String fileName,
    List<String> extensions = const [],
    String? initialDirectory,
  }) => _show(
    'saveFile',
    title: title,
    fileName: fileName,
    extensions: extensions,
    initialDirectory: initialDirectory,
  );

  static Future<String?> _show(
    String method, {
    required String title,
    required List<String> extensions,
    String? fileName,
    String? initialDirectory,
  }) async {
    try {
      return await _channel.invokeMethod<String>(method, {
        'title': title,
        'fileName': fileName,
        'extensions': extensions,
        'initialDirectory': initialDirectory,
      });
    } on PlatformException {
      return null;
    } on MissingPluginException {
      return null;
    }
  }
}
