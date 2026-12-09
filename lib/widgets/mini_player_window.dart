import 'package:flutter/material.dart';
import 'package:flutter_riverpod/legacy.dart';
import 'package:aqloss/providers/player_provider.dart';

final miniPlayerActiveProvider = StateProvider<bool>((ref) => false);

class MiniPlayerWindow {
  MiniPlayerWindow._();

  static Future<void> toggle(BuildContext context) async {
    // Multi-window playback UI is temporarily disabled on Linux.
  }

  static Future<void> onTrackChanged(String? path) async {}
}

Future<void> pushMiniPlayerState(PlayerState player) async {}

class MiniPlayerOverlay extends StatelessWidget {
  final Widget child;
  const MiniPlayerOverlay({super.key, required this.child});

  @override
  Widget build(BuildContext context) => child;
}
