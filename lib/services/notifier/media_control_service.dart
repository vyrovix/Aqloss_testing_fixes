import 'dart:typed_data';

import 'package:aqloss/providers/player_provider.dart';
import 'package:aqloss/src/rust/api.dart' as backend;
import 'package:aqloss/util/mpris_loop.dart';

import 'media_control_linux.dart';

class MediaControlService {
  MediaControlService._();

  static bool _initialized = false;
  static String? _lastArtPath;
  static Uint8List? _lastArtBytes;
  static LoopMode _loopMode = LoopMode.off;
  static PlayerState? _pending;
  static bool _publishing = false;

  static Future<void> init({
    required void Function() onPlay,
    required void Function() onPause,
    required void Function() onNext,
    required void Function() onPrevious,
    required void Function(Duration) onSeek,
    void Function(LoopMode)? onLoopModeChanged,
    void Function(bool)? onShuffleChanged,
  }) async {
    if (_initialized) return;
    await MediaControlPlatform.init(
      onPlay: onPlay,
      onPause: onPause,
      onNext: onNext,
      onPrevious: onPrevious,
      onSeek: onSeek,
      onLoopStatus: onLoopModeChanged == null
          ? null
          : (status) => onLoopModeChanged(loopModeFromMpris(status, _loopMode)),
      onShuffle: onShuffleChanged,
    );
    _initialized = true;
    if (_pending != null) await update(_pending!);
  }

  static Future<void> update(PlayerState state) async {
    _pending = state;
    if (!_initialized || _publishing) return;
    _publishing = true;
    try {
      while (_pending != null) {
        final next = _pending!;
        _pending = null;
        await _publish(next);
      }
    } finally {
      _publishing = false;
      if (_pending != null) await update(_pending!);
    }
  }

  static Future<void> _publish(PlayerState state) async {
    final track = state.currentTrack;
    if (track == null) {
      MediaControlPlatform.clear();
      _lastArtPath = null;
      _lastArtBytes = null;
      return;
    }

    _loopMode = state.loopMode;
    Uint8List? art;
    if (track.path != _lastArtPath) {
      final pathSnapshot = track.path;
      _lastArtPath = pathSnapshot;
      _lastArtBytes = null;
      try {
        final bytes = await backend.readAlbumArt(path: pathSnapshot);
        if (_lastArtPath == pathSnapshot && bytes != null) {
          _lastArtBytes = Uint8List.fromList(bytes);
        }
      } catch (_) {}
    }
    art = _lastArtBytes;

    await MediaControlPlatform.update(
      title: track.displayTitle,
      artist: track.displayArtist,
      album: track.album ?? '',
      isPlaying: state.status == PlayerStatus.playing,
      position: state.position,
      duration: track.duration,
      artBytes: art,
      loopStatus: mprisLoopStatus(state.loopMode),
      shuffle: state.shuffle,
    );
  }

  static void dispose() {
    _initialized = false;
    _pending = null;
    _publishing = false;
    _lastArtPath = null;
    _lastArtBytes = null;
    _loopMode = LoopMode.off;
    MediaControlPlatform.dispose();
  }
}
