// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:novmic_lite/main.dart';
import 'package:novmic_lite/workspace.dart';

void main() {
  test('IME repeat and prefix are suppressed only within one interval', () {
    final echo = EchoWindow()..arm('春天');
    expect(echo.delay('春'), greaterThan(0));
    expect(echo.delay('春天'), -1);
    expect(echo.delay('春天'), 0);
    echo.arm('春天');
    expect(echo.delay('秋天'), 0);
    expect(echo.delay('春天'), 0);
  });
  test('IME duplicate after interval is intentional', () async {
    final echo = EchoWindow()..arm('再次发送');
    await Future<void>.delayed(const Duration(milliseconds: 900));
    expect(echo.delay('再次发送'), 0);
  });
  testWidgets('Chinese license reachable', (tester) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const LiteApp());
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('更多功能'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('关于 novmic Lite'));
    await tester.tap(find.text('关于 novmic Lite'));
    await tester.pumpAndSettle();
    expect(find.textContaining('9hao.maker'), findsOneWidget);
    await tester.tap(find.text('软件使用许可'));
    await tester.pumpAndSettle();
    expect(find.byType(SelectableText), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
  });
  testWidgets('diagnostic log page reachable', (tester) async {
    SharedPreferences.setMockInitialValues({});
    await tester.pumpWidget(const LiteApp());
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('更多功能'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('关于 novmic Lite'));
    await tester.tap(find.text('关于 novmic Lite'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('运行日志'));
    await tester.pumpAndSettle();
    expect(find.text('复制日志'), findsOneWidget);
    expect(find.text('清空'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
  });
  for (final size in [
    const Size(320, 540),
    const Size(360, 318),
    const Size(320, 198)
  ]) {
    testWidgets('input at $size', (tester) async {
      SharedPreferences.setMockInitialValues({});
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = size;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      await tester.pumpWidget(const LiteApp());
      await tester.pumpAndSettle();
      expect(find.text('发送'), findsOneWidget);
      expect(find.byTooltip('更多功能'), findsOneWidget);
      await tester.pumpWidget(const SizedBox());
    });
  }
}
