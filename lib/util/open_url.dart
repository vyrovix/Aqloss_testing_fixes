import 'dart:io';

Future<void> openExternalUrl(String url) async {
  await Process.start('xdg-open', [url], mode: ProcessStartMode.detached);
}
