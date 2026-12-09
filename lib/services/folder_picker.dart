import 'dart:io';

import 'package:aqloss/l10n/l10n.dart';
import 'package:aqloss/util/notices.dart';
import 'package:aqloss/widgets/folder_browser_dialog.dart';
import 'package:aqloss/widgets/q_toast.dart';
import 'package:flutter/widgets.dart';

class DirectoryPickerException implements Exception {
  final String message;
  const DirectoryPickerException(this.message);

  @override
  String toString() => message;
}

const kFirstMusicFolderPref = 'aqloss_first_music_folder_prompted';

bool shouldPromptFirstMusicFolder({
  required bool prompted,
  required bool initDone,
  required bool foldersEmpty,
}) => !prompted && initDone && foldersEmpty;

Future<void> addMusicFolderFromPicker(
  BuildContext context, {
  required Future<void> Function(String path) onAdded,
}) async {
  if (!context.mounted) return;
  try {
    final path = await pickLibraryFolder(context);
    if (path == null) return;
    await onAdded(path);
  } on DirectoryPickerException catch (e) {
    if (context.mounted) QToast.show(context, tr(e.message));
  }
}

Future<String?> pickLibraryFolder(BuildContext context) async {
  final raw = await pickDirectory(context, dialogTitle: 'Select music folder');
  if (raw == null) return null;
  if (!await Directory(raw).exists()) {
    throw const DirectoryPickerException(kFolderPickFailedMessage);
  }
  return raw;
}

Future<String?> pickDirectory(
  BuildContext context, {
  String dialogTitle = 'Select folder',
  String? initialDirectory,
}) => FolderBrowserDialog.show(
  context,
  title: dialogTitle,
  initialDirectory: initialDirectory,
);
