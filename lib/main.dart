import 'dart:io';

import 'package:aqloss/services/file_open_service.dart';
import 'package:aqloss/services/linux_window_service.dart';
import 'package:aqloss/src/rust/frb_generated.dart';
import 'package:aqloss/util/logger.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:aqloss/services/preferences_store.dart';

import 'app.dart';
import 'plugins/plugin_registry.dart';
import 'providers/plugin_provider.dart';
import 'providers/settings_provider.dart';
import 'services/audio_service.dart';
import 'services/discord_service.dart';

final _container = ProviderContainer();

void main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  await LinuxWindowService.initialize();

  final executableDirectory = File(Platform.resolvedExecutable).parent;
  final rustLibrary = executableDirectory.path + '/lib/libaqloss_rust_core.so';
  await AqlossCore.init(
    externalLibrary: ExternalLibrary.open(rustLibrary),
  );
  await Logger.init();

  runApp(
    UncontrolledProviderScope(container: _container, child: const AqlossApp()),
  );

  WidgetsBinding.instance.addPostFrameCallback((_) async {
    try {
      final (deviceId, exclusive, volume) = await _loadStartupPrefs();
      final prefs = await AqlossPreferences.getInstance();
      final settings = await _loadSettingsState(prefs);
      await AudioService.init(
        deviceId: deviceId,
        exclusive: exclusive,
        volume: volume,
        settings: settings,
      );
      DiscordService.enabled = settings.discordRpc;

      await PluginRegistry.instance.init();
      _container.read(pluginProvider.notifier).refresh();
      FileOpenService.instance.init();
    } catch (e, st) {
      Logger.errorFrontend('[aqloss] main init error: $e\n$st');
    }
  });
}

Future<(String?, bool, double)> _loadStartupPrefs() async {
  try {
    final p = await AqlossPreferences.getInstance();
    final deviceId = p.getString('aqloss_selected_device_id');
    final modeIdx =
        p.getInt('aqloss_output_mode') ?? platformDefaultOutputMode().index;
    final exclusive = modeIdx == AudioOutputMode.exclusive.index;
    final volume = (p.getDouble('aqloss_volume') ?? 1.0).clamp(0.0, 1.0);
    return (deviceId, exclusive, volume);
  } catch (_) {
    return (
      null,
      platformDefaultOutputMode() == AudioOutputMode.exclusive,
      1.0,
    );
  }
}

Future<SettingsState> _loadSettingsState(AqlossPreferences p) async {
  return SettingsState(
    notchFilter: p.getBool('aqloss_notch_filter') ?? true,
    skipSilence: p.getBool('aqloss_skip_silence') ?? false,
    replayGainMode:
        ReplayGainMode.values[(p.getInt('aqloss_replay_gain') ?? 0).clamp(
          0,
          ReplayGainMode.values.length - 1,
        )],
    replayGainPreamp: (p.getDouble('aqloss_replay_gain_preamp') ?? 0.0).clamp(
      -12,
      12,
    ),
    gaplessPlayback: p.getBool('aqloss_gapless') ?? true,
    eqEnabled: p.getBool('aqloss_eq_enabled') ?? false,
    eqGains: () {
      final raw = p.getStringList('aqloss_eq_gains');
      return raw != null
          ? raw.map((s) => double.tryParse(s) ?? 0.0).take(10).toList()
          : List<double>.filled(10, 0.0);
    }(),
    stereoWidth: (p.getDouble('aqloss_stereo_width') ?? 1.0).clamp(0.0, 2.0),
    haasMs: (p.getDouble('aqloss_haas_ms') ?? 0.0).clamp(0.0, 25.0),
    discordRpc: p.getBool('aqloss_discord_rpc') ?? platformDefaultDiscordRpc(),
  );
}
