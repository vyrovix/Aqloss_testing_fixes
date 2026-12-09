import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// Window controls implemented by the Rust/GTK Linux runner.
class LinuxWindowService {
  LinuxWindowService._();

  static const MethodChannel _channel = MethodChannel('aqloss/window');
  static final ValueNotifier<bool> maximized = ValueNotifier<bool>(false);
  static Future<void> Function()? onCloseRequested;
  static void Function()? onFocus;
  static bool _initialized = false;

  static Future<void> initialize() async {
    if (_initialized) return;
    _initialized = true;
    _channel.setMethodCallHandler((call) async {
      switch (call.method) {
        case 'onMaximize':
          maximized.value = true;
          break;
        case 'onUnmaximize':
          maximized.value = false;
          break;
        case 'onCloseRequested':
          await onCloseRequested?.call();
          break;
        case 'onFocus':
          onFocus?.call();
          break;
      }
    });
    try {
      maximized.value = await _channel.invokeMethod<bool>('isMaximized') ?? false;
    } on PlatformException {
      // The channel is only available in the bundled Linux runner.
    } on MissingPluginException {
      // Allows widgets to be used in tests without the desktop host.
    }
  }

  static Future<void> startDragging() => _invoke('startDragging');
  static Future<void> minimize() => _invoke('minimize');
  static Future<void> maximize() async {
    maximized.value = true;
    await _invoke('maximize');
  }

  static Future<void> unmaximize() async {
    maximized.value = false;
    await _invoke('unmaximize');
  }

  static Future<void> toggleMaximize() async {
    if (maximized.value) {
      await unmaximize();
    } else {
      await maximize();
    }
  }

  /// Completes an OS/window-manager close request after the app has shut down.
  static Future<void> allowClose() => _invoke('allowClose');

  static Future<void> requestClose() => _invoke('requestClose');

  static Future<void> _invoke(String method) async {
    try {
      await _channel.invokeMethod<void>(method);
    } on PlatformException {
      // No-op when a native host is not present.
    } on MissingPluginException {
      // No-op when a native host is not present.
    }
  }
}
