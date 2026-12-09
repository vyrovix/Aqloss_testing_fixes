import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/legacy.dart';

const _channel = MethodChannel('xyz.nokarin.aqloss/window_chrome');

// Linux maximized/fullscreen: no app-window inset
final windowFlushProvider = StateProvider<bool>((ref) => false);

void bindWindowChromeChannel(void Function(bool flush) onFlush) {
  if (!Platform.isLinux) return;
  _channel.setMethodCallHandler((call) async {
    if (call.method == 'setFlush') {
      final flush = call.arguments == true;
      onFlush(flush);
      if (flush) {
        // Wait until the edge-to-edge Flutter layout is actually painted
        // before GTK begins resizing the window into fullscreen.
        WidgetsBinding.instance.scheduleFrame();
        await WidgetsBinding.instance.endOfFrame;
        await _channel.invokeMethod<void>('fullscreenLayoutReady');
      }
    }
  });
  _channel
      .invokeMethod<bool>('getFlush')
      .then((value) {
        if (value != null) onFlush(value);
      })
      .catchError((_) {});
}
