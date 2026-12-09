import 'dart:io';

import 'package:path/path.dart' as p;

/// Linux/XDG application paths without a Flutter native path-provider plugin.
///
/// Keep this interface small and app-specific: another desktop host can
/// provide equivalent directories without changing the services that use them.
class AqlossPaths {
  AqlossPaths._();

  static const String _applicationId = 'xyz.nokarin.aqloss';

  static Future<Directory> applicationSupportDirectory() async {
    final dataHome = _dataHome;
    final applicationDirectory = Directory(p.join(dataHome, _applicationId));
    if (await applicationDirectory.exists()) return applicationDirectory;

    // Preserve data created by older packages that used the executable name
    // as the support-directory fallback when no application ID was available.
    for (final legacyName in const ['Aqloss', 'aqloss']) {
      final legacyDirectory = Directory(p.join(dataHome, legacyName));
      if (await legacyDirectory.exists()) return legacyDirectory;
    }

    await applicationDirectory.create(recursive: true);
    return applicationDirectory;
  }

  static Future<Directory> temporaryDirectory() async {
    final configured = Platform.environment['TMPDIR'];
    final directory = Directory(
      configured == null || configured.isEmpty ? '/tmp' : configured,
    );
    if (!await directory.exists()) {
      await directory.create(recursive: true);
    }
    return directory;
  }

  static String get _dataHome {
    final configured = Platform.environment['XDG_DATA_HOME'];
    if (configured != null &&
        configured.isNotEmpty &&
        p.isAbsolute(configured)) {
      return configured;
    }

    final home = Platform.environment['HOME'];
    if (home == null || home.isEmpty) {
      throw StateError(
        'HOME is not set; cannot resolve the Aqloss data directory',
      );
    }
    return p.join(home, '.local', 'share');
  }
}
