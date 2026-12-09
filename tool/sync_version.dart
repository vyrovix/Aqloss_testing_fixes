// Syncs version.yaml to the Flutter app, Rust crates, and Linux metadata.

import 'dart:io';

void main() {
  final root = Directory.current;
  if (!File('${root.path}/pubspec.yaml').existsSync()) {
    stderr.writeln('Run this from the repository root.');
    exit(1);
  }

  final versionFile = File('${root.path}/version.yaml');
  if (!versionFile.existsSync()) {
    stderr.writeln('Missing version.yaml');
    exit(1);
  }

  String? version;
  String? build;
  for (final line in versionFile.readAsLinesSync()) {
    final trimmed = line.trim();
    if (trimmed.startsWith('version:')) {
      version = trimmed.substring('version:'.length).trim();
    } else if (trimmed.startsWith('build:')) {
      build = trimmed.substring('build:'.length).trim();
    }
  }

  if (version == null || build == null ||
      !RegExp(r'^\d+\.\d+\.\d+$').hasMatch(version) ||
      !RegExp(r'^\d+$').hasMatch(build)) {
    stderr.writeln('version.yaml must define a semantic version and numeric build.');
    exit(1);
  }

  final pubspecVersion = '$version+$build';
  _replaceInFile(
    '${root.path}/pubspec.yaml',
    RegExp(r'^version:\s*.+$', multiLine: true),
    'version: $pubspecVersion',
  );
  for (final manifest in [
    '${root.path}/rust/Cargo.toml',
    '${root.path}/linux/runner/Cargo.toml',
    '${root.path}/tools/aqloss-build/Cargo.toml',
  ]) {
    _replaceInFile(
      manifest,
      RegExp(r'^version\s*=\s*".+"$', multiLine: true),
      'version = "$version"',
    );
  }

  _syncLinuxMetainfo(root.path, version);
  File('${root.path}/lib/app_version.dart').writeAsStringSync('''
const String kAppVersion = '$version';
const int kAppBuildNumber = $build;
''');
  stdout.writeln('Synced Aqloss $pubspecVersion');
}

void _syncLinuxMetainfo(String root, String version) {
  final path = '$root/linux/xyz.nokarin.aqloss.metainfo.xml';
  final file = File(path);
  if (!file.existsSync()) return;
  var content = file.readAsStringSync();
  final releasePattern = RegExp(r'(<release version=")[^"]+(" date="[^"]+">)');
  if (!releasePattern.hasMatch(content)) {
    stderr.writeln('No <release version="..."> found in metainfo.xml');
    exit(1);
  }
  content = content.replaceFirstMapped(
    releasePattern,
    (match) => '${match.group(1)}$version${match.group(2)}',
  );
  final urlPattern = RegExp(
    r'(<url type="details">https://github\.com/nokarin-dev/aqloss/releases/tag/v)[^<]+(</url>)',
  );
  if (urlPattern.hasMatch(content)) {
    content = content.replaceFirstMapped(
      urlPattern,
      (match) => '${match.group(1)}$version${match.group(2)}',
    );
  }
  file.writeAsStringSync(content);
}

void _replaceInFile(String path, RegExp pattern, String replacement) {
  final file = File(path);
  if (!file.existsSync()) {
    stderr.writeln('Missing version target: $path');
    exit(1);
  }
  final content = file.readAsStringSync();
  if (!pattern.hasMatch(content)) {
    stderr.writeln('No version field found in $path');
    exit(1);
  }
  file.writeAsStringSync(content.replaceFirst(pattern, replacement));
}
