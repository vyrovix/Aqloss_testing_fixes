import 'dart:convert';
import 'dart:io';

import 'package:aqloss/models/playlist.dart';
import 'package:aqloss/providers/settings_provider.dart';
import 'package:aqloss/util/notices.dart';
import 'package:aqloss/util/settings_backup.dart';
import 'package:aqloss/services/linux_file_picker.dart';

const _kExtension = 'json';
const _kFileName = 'aqloss-backup.json';

class BackupExportResult {
  final bool success;
  final String? savedPath;
  final String? error;
  const BackupExportResult.ok(this.savedPath) : success = true, error = null;
  const BackupExportResult.fail(this.error) : success = false, savedPath = null;
}

class BackupImportResult {
  final bool success;
  final SettingsBackupPayload? payload;
  final String? error;
  const BackupImportResult.ok(this.payload) : success = true, error = null;
  const BackupImportResult.fail(this.error) : success = false, payload = null;
}

class SettingsBackupService {
  SettingsBackupService._();

  static Future<BackupExportResult> export({
    required SettingsState settings,
    required List<Playlist> playlists,
    required List<String> folders,
  }) async {
    try {
      final json = jsonEncode(
        encodeBackup(
          settings: settings,
          playlists: playlists,
          folders: folders,
        ),
      );

      final savePath = await LinuxFilePicker.saveFile(
        title: 'Export backup',
        fileName: _kFileName,
        extensions: [_kExtension],
      );
      if (savePath == null) return const BackupExportResult.fail(null);
      await File(savePath).writeAsString(json, flush: true);
      return BackupExportResult.ok(savePath);
    } catch (_) {
      return const BackupExportResult.fail(kBackupSaveFailedMessage);
    }
  }

  static Future<BackupImportResult> import() async {
    try {
      final path = await LinuxFilePicker.pickFile(
        title: 'Restore backup',
        extensions: [_kExtension],
      );
      if (path == null) return const BackupImportResult.fail(null);
      final raw = await File(path).readAsString();
      return parseBackupText(raw);
    } catch (_) {
      return const BackupImportResult.fail(kBackupFailedMessage);
    }
  }

  static BackupImportResult parseBackupText(String raw) {
    Object? decoded;
    try {
      decoded = jsonDecode(raw);
    } catch (_) {
      return const BackupImportResult.fail(kBackupFailedMessage);
    }
    final payload = decodeBackup(decoded);
    if (payload == null) {
      return const BackupImportResult.fail(kBackupInvalidMessage);
    }
    return BackupImportResult.ok(payload);
  }
}
