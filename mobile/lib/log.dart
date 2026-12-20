// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// On-device diagnostics. Only lifecycle, network and protocol metadata should
/// be passed here; never message text, pairing codes, nonces or proofs.
class AppLog {
  static const _channel = MethodChannel('novmic/logs');
  static const _maxBytes = 512 * 1024;
  static Directory? _dir;
  static File? _file;

  static String? get directory => _dir?.path;
  static String? get filePath => _file?.path;
  static bool get enabled => _file != null;

  static Future<void> init() async {
    try {
      final path = await _channel.invokeMethod<String>('dir');
      if (path == null || path.isEmpty) return;
      final dir = Directory(path);
      await dir.create(recursive: true);
      _dir = dir;
      _file = File('${dir.path}/novmic-lite.log');
      info('app', 'logger started');
    } catch (error) {
      debugPrint('novmic log unavailable: $error');
    }
  }

  @visibleForTesting
  static void configureForTest(Directory dir) {
    _dir = dir;
    _file = File('${dir.path}/novmic-lite.log');
  }

  @visibleForTesting
  static void resetForTest() {
    _dir = null;
    _file = null;
  }

  static void info(String tag, String message) => _write('INFO', tag, message);
  static void warn(String tag, String message) => _write('WARN', tag, message);
  static void error(String tag, String message) => _write('ERROR', tag, message);

  static void _write(String level, String tag, String message) {
    final line =
        '${DateTime.now().toUtc().toIso8601String()} [$level] [$tag] ${sanitize(message)}';
    debugPrint(line);
    final file = _file;
    if (file == null) return;
    try {
      if (file.existsSync() && file.lengthSync() > _maxBytes) _rotate(file);
      file.writeAsStringSync('$line\n', mode: FileMode.append, flush: true);
    } catch (_) {
      // File logging must never break the main flow.
    }
  }

  static void _rotate(File file) {
    final second = File('${file.path}.2');
    final first = File('${file.path}.1');
    if (second.existsSync()) second.deleteSync();
    if (first.existsSync()) first.renameSync(second.path);
    file.renameSync(first.path);
  }

  static Future<List<String>> recent({int maxLines = 300}) async {
    final file = _file;
    if (file == null) return const [];
    final lines = <String>[];
    for (final candidate in [
      File('${file.path}.2'),
      File('${file.path}.1'),
      file,
    ]) {
      try {
        if (candidate.existsSync()) lines.addAll(await candidate.readAsLines());
      } catch (_) {}
    }
    return lines.length > maxLines
        ? lines.sublist(lines.length - maxLines)
        : lines;
  }

  static Future<void> clear() async {
    final file = _file;
    if (file == null) return;
    for (final candidate in [
      file,
      File('${file.path}.1'),
      File('${file.path}.2'),
    ]) {
      try {
        if (candidate.existsSync()) await candidate.delete();
      } catch (_) {}
    }
    info('app', 'log cleared');
  }

  /// Redacts 12-digit pairing codes and long hex secrets, removes line breaks
  /// and caps one entry so accidental payloads cannot flood the log.
  static String sanitize(String value) {
    var text = value.replaceAllMapped(
      RegExp(r'(^|\D)\d{12}(?=\D|$)'),
      (match) => '${match[1]}[redacted]',
    );
    text = text.replaceAll(RegExp(r'\b[0-9a-fA-F]{32,}\b'), '[redacted]');
    text = text.replaceAll(RegExp(r'[\r\n]+'), ' ').trim();
    if (text.length > 500) text = '${text.substring(0, 500)}…';
    return text;
  }
}
