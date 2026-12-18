import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:novmic_lite/main.dart';
import 'package:novmic_lite/workspace.dart';

void main() {
  test('local addresses and proof of pairing', () {
    expect(isLanAddress('192.168.137.1'), isTrue);
    expect(isLanAddress('172.32.0.1'), isFalse);
    expect(isLanAddress('example.com'), isFalse);
    final pairing = Pairing();
    final reply = jsonDecode(pairing.answer('012345678901', {'nonce': 'abc'}));
    expect(pairing.verify({'proof': 'bad'}), isFalse);
    expect(
        pairing.verify({
          'proof': signMessage('012345678901', "pc:${reply['client_nonce']}")
        }),
        isFalse);
  });
  testWidgets('compact display exposes pairing and text controls',
      (tester) async {
    SharedPreferences.setMockInitialValues({});
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(340, 620);
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    await tester.pumpWidget(const LiteApp());
    await tester.pumpAndSettle();
    expect(find.text('novmic Lite'), findsOneWidget);
    expect(find.byType(TextField), findsOneWidget);
    expect(find.byIcon(Icons.delete_outline), findsOneWidget);
    expect(find.byIcon(Icons.dialpad_rounded), findsOneWidget);
    await tester.tap(find.byIcon(Icons.dialpad_rounded));
    await tester.pumpAndSettle();
    expect(find.byType(TextField), findsNWidgets(4));
    await tester.pumpWidget(const SizedBox());
  });
}
