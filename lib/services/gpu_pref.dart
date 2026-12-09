import 'dart:io';

import 'package:path/path.dart' as p;

class GpuPref {
  static Directory dir() {
    final configured = Platform.environment['XDG_DATA_HOME'];
    final dataHome = configured != null &&
            configured.isNotEmpty &&
            p.isAbsolute(configured)
        ? configured
        : p.join(Platform.environment['HOME'] ?? '', '.local', 'share');
    return Directory(p.join(dataHome, 'xyz.nokarin.aqloss'));
  }

  static File file() => File(p.join(dir().path, 'hw_accel'));

  static Future<void> write(bool enabled) async {
    final destination = file();
    await destination.parent.create(recursive: true);
    final temporary = File('${destination.path}.tmp');
    await temporary.writeAsString(enabled ? '1\n' : '0\n', flush: true);
    await temporary.rename(destination.path);
  }
}
