import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:novmic_lite/workspace.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;

  test('only a matching successful PC receipt can clear a draft', () async {
    SharedPreferences.setMockInitialValues({'auto_send_enabled': false});
    final app = Workspace(allowLoopback: true);
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    final client = Completer<WebSocket>();
    final frames = <Map<String, dynamic>>[];
    final sub = server.listen((request) async {
      final socket = await WebSocketTransformer.upgrade(request);
      client.complete(socket);
      socket.listen((dynamic event) {
        final message = jsonDecode(event as String) as Map<String, dynamic>;
        if (message['type'] == 'pair') {
          socket.add(jsonEncode({
            'type': 'connected',
            'proof':
                signMessage('123456789012', "pc:${message['client_nonce']}"),
            'sync_enabled': true,
            'text_receipts': true
          }));
        }
        if (message['type'] == 'text') {
          frames.add(message);
        }
      });
      socket.add(jsonEncode({
        'type': 'challenge',
        'nonce': 'sample',
        'sync_enabled': true,
        'text_receipts': true,
      }));
    });

    Future<void> waitFor(bool Function() condition) async {
      for (var i = 0; i < 160 && !condition(); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 15));
      }
      expect(condition(), isTrue);
    }

    try {
      await app.initialize();
      await app.setManualServer(
          ip: '127.0.0.1', deviceId: "123456789012", port: server.port);
      final socket = await client.future.timeout(const Duration(seconds: 5));
      await waitFor(() => app.isConnected);
      void reply(int index, bool success) {
        socket.add(jsonEncode({
          'type': 'ack',
          'request_id': frames[index]['request_id'],
          'success': success,
          'clear_input': success,
        }));
      }

      app.textController.text = '原始草稿';
      var sending = app.sendTextOrEnter();
      await waitFor(() => frames.length == 1);
      expect(app.textController.text, '原始草稿');
      reply(0, false);
      expect(await sending, isFalse);
      expect(app.textController.text, '原始草稿');

      sending = app.sendTextOrEnter();
      await waitFor(() => frames.length == 2);
      app.textController.text = '下一段草稿';
      reply(1, true);
      expect(await sending, isTrue);
      expect(app.textController.text, '下一段草稿');

      sending = app.sendTextOrEnter();
      await waitFor(() => frames.length == 3);
      reply(1, true);
      expect(app.textController.text, '下一段草稿');
      reply(2, true);
      expect(await sending, isTrue);
      expect(app.textController.text, isEmpty);

      await app.toggleAutoSend();
      app.textController.text = '自动投送';
      await waitFor(() => frames.length == 4);
      reply(3, false);
      await Future<void>.delayed(const Duration(milliseconds: 1300));
      expect(app.textController.text, '自动投送');
      app.textController.text = '自动投送第二次';
      await waitFor(() => frames.length == 5);
      reply(4, true);
      await waitFor(() => app.textController.text.isEmpty);
      await app.toggleAutoEnter();
      app.textController.text = '发送给 Agent';
      await waitFor(() => frames.length == 6);
      expect(frames[5]['send_mode'], 'shadow');
      expect(frames[5]['auto_enter'], isFalse);
      expect(app.textController.text, '发送给 Agent');
      reply(5, true);
      await waitFor(() => frames.length == 7);
      expect(frames[6]['send_mode'], 'commit');
      expect(frames[6]['auto_enter'], isTrue);
      expect(app.textController.text, '发送给 Agent');
      reply(6, true);
      await waitFor(() => app.textController.text.isEmpty);

      await app.toggleAutoSend();
      app.textController.text = '手动发送给 Agent';
      await Future<void>.delayed(const Duration(milliseconds: 1150));
      expect(frames, hasLength(7));
      sending = app.sendTextOrEnter();
      await waitFor(() => frames.length == 8);
      reply(7, true);
      await waitFor(() => frames.length == 9);
      expect(frames[8]['send_mode'], 'commit');
      expect(frames[8]['auto_enter'], isTrue);
      reply(8, false);
      expect(await sending, isFalse);
      expect(app.textController.text, '手动发送给 Agent');

      sending = app.sendTextOrEnter();
      await waitFor(() => frames.length == 10);
      expect(frames[9]['send_mode'], 'commit');
      reply(9, true);
      expect(await sending, isTrue);
      expect(app.textController.text, isEmpty);
    } finally {
      app.dispose();
      await sub.cancel();
      await server.close(force: true);
    }
  });
}
