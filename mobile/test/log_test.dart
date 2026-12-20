// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:novmic_lite/log.dart';

void main() {
  test('log sanitizer removes secrets and line breaks', () {
    final hex = List.filled(32, 'a').join();
    expect(AppLog.sanitize('code 012345678901 rejected'),
        'code [redacted] rejected');
    expect(AppLog.sanitize('proof=$hex'), 'proof=[redacted]');
    expect(AppLog.sanitize('a\nb\r\nc'), 'a b c');
    expect(AppLog.sanitize(List.filled(600, 'x').join()).length, 501);
  });

  test('log rotates and can be read and cleared', () async {
    final dir = await Directory.systemTemp.createTemp('novmic-log-');
    addTearDown(() async {
      AppLog.resetForTest();
      if (dir.existsSync()) await dir.delete(recursive: true);
    });
    AppLog.configureForTest(dir);
    final file = File('${dir.path}/novmic-lite.log');
    file.writeAsStringSync(List.filled(512 * 1024 + 1, 'x').join());
    AppLog.info('test', 'hello');
    expect(File('${file.path}.1').existsSync(), isTrue);
    expect(file.readAsStringSync(), contains('[test] hello'));
    final lines = await AppLog.recent(maxLines: 2);
    expect(lines.last, contains('[test] hello'));
    await AppLog.clear();
    final cleared = await AppLog.recent();
    expect(cleared.any((line) => line.contains('log cleared')), isTrue);
    expect(File('${file.path}.1').existsSync(), isFalse);
  });
}
