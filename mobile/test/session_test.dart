import 'dart:convert';
import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:novmic_lite/workspace.dart';
import 'package:shared_preferences/shared_preferences.dart';

const code = '012345678901';
Map<String, dynamic> device(String pin, String ip) => {
      'ip': ip,
      'device_id': pin,
      'port': 9757,
      'name': 'Office',
      'type': 'novmic_lite',
      'v': 1
    };

Future<void> until(bool Function() predicate) async {
  for (int i = 0; i < 180 && !predicate(); i++) {
    await Future<void>.delayed(const Duration(milliseconds: 20));
  }
  expect(predicate(), isTrue);
}

class Stub {
  Stub(this.key);
  final String key;
  final frames = <Json>[];
  final clients = <WebSocket>{};
  late HttpServer server;
  bool lost = false;
  int sessions = 0;
  Future<void> start() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    server.listen((request) async {
      final socket = await WebSocketTransformer.upgrade(request);
      clients.add(socket);
      socket.add(jsonEncode({'type': 'challenge', 'nonce': 'fixture'}));
      socket.listen((dynamic value) {
        final frame = jsonDecode(value as String) as Json;
        if (frame['type'] == 'pair') {
          sessions++;
          expect(frame['proof'], signMessage(key, 'phone:fixture'));
          socket.add(jsonEncode({
            'type': 'connected',
            'proof': signMessage(key, "pc:${frame['client_nonce']}"),
            'text_receipts': true
          }));
        } else {
          frames.add(frame);
          if (!lost && frame['type'] == 'text') {
            socket.add(jsonEncode({
              'type': 'ack',
              'success': true,
              'request_id': frame['request_id']
            }));
          }
        }
      }, onDone: () => clients.remove(socket));
    });
  }

  Host get host => Host(key, server.port, ['127.0.0.1']);
  Future<void> close() async {
    for (final socket in [...clients]) {
      await socket.close();
    }
    await server.close(force: true);
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  HttpOverrides.global = null;
  test('upgrade from 1.5.0 preserves selected host, routes and custom names',
      () async {
    final first = device(code, '10.0.0.5')
      ..addAll({
        'custom_name': '工作台',
        'ips': ['10.0.0.8', '10.0.0.5']
      });
    final second = device('222222222222', '172.16.0.23');
    SharedPreferences.setMockInitialValues({
      'saved_servers_v2': jsonEncode([first, second, {}]),
      'active_device_id': code,
      'saved_server': jsonEncode(first)
    });
    final prefs = await SharedPreferences.getInstance();
    final book = AddressBook(prefs)..read();
    expect(book.active, code);
    expect(book.entries.length, 2);
    expect(book.entries[code]!.routes, ['10.0.0.5', '10.0.0.8']);
    book.add(Host.parse(device(code, '192.168.1.4')));
    expect(book.entries[code]!.label, '工作台');
    book.active = '222222222222';
    await book.persist();
    final restored = AddressBook(prefs)..read();
    expect(restored.active, book.active);
    expect(restored.entries[code]!.routes.first, '192.168.1.4');
  });
  test('single saved device and malformed list', () async {
    SharedPreferences.setMockInitialValues({
      'saved_server': jsonEncode(device(code, '192.168.1.4')),
      'saved_servers_v2': '{'
    });
    final book = AddressBook(await SharedPreferences.getInstance())..read();
    expect(book.active, code);
  });
  test('removing saved computers persists remaining and empty books', () async {
    final second = device('222222222222', '172.16.0.23');
    SharedPreferences.setMockInitialValues({
      'saved_servers_v2': jsonEncode([device(code, '192.168.1.4'), second]),
      'active_device_id': code,
      'saved_server': jsonEncode(device(code, '192.168.1.4'))
    });
    final prefs = await SharedPreferences.getInstance();
    final book = AddressBook(prefs)..read();
    expect(book.remove(code)?.pin, code);
    expect(book.active, '222222222222');
    await book.persist();
    final remaining = AddressBook(prefs)..read();
    expect(remaining.entries.keys, ['222222222222']);
    expect(remaining.active, '222222222222');
    expect(remaining.remove('222222222222')?.pin, '222222222222');
    expect(remaining.active, isNull);
    await remaining.persist();
    final empty = AddressBook(prefs)..read();
    expect(empty.entries, isEmpty);
    expect(empty.active, isNull);
    expect(prefs.getString('active_device_id'), isNull);
    expect(prefs.getString('saved_server'), isNull);
  });
  for (final bad in [
    {'type': 'other'},
    {'v': 2},
    {'port': 65536},
    {'port': 0},
    {'ip': '8.8.8.8'},
    {'device_id': 'abc'}
  ]) {
    test('reject unsuitable code $bad', () {
      expect(() => Host.scan(jsonEncode({...device(code, '10.1.2.3'), ...bad})),
          throwsFormatException);
    });
  }
  test('untrusted and duplicate secondary addresses removed', () {
    final host = Host.scan(jsonEncode({
      ...device(code, '10.1.2.3'),
      'ips': ['10.1.2.3', '192.168.1.3', '127.0.0.1', 'example.org']
    }));
    expect(host.routes, ['10.1.2.3', '192.168.1.3']);
  });
  group('sessions', () {
    late Stub pc;
    late Workspace model;
    setUp(() async {
      SharedPreferences.setMockInitialValues({'auto_send_enabled': false});
      pc = Stub(code);
      await pc.start();
      model = Workspace(
          allowLoopback: true, timeout: const Duration(milliseconds: 300));
      await model.initialize();
      expect(await model.pair(pc.host), true);
      await until(() => model.isConnected);
    });
    tearDown(() async {
      model.dispose();
      await pc.close();
    });
    test('foreground only plus reconnect after socket loss', () async {
      model.lifecycle(AppLifecycleState.paused);
      await until(() => pc.clients.isEmpty);
      expect(model.isConnected, false);
      model.lifecycle(AppLifecycleState.resumed);
      await until(() => model.isConnected);
      final before = pc.sessions;
      await pc.clients.last.close();
      await until(() => pc.sessions > before && model.isConnected);
    });
    test('multi device selection routes commands to one PC', () async {
      final b = Stub('222222222222');
      await b.start();
      try {
        expect(await model.pair(b.host), true);
        await until(() => model.isConnected);
        await model.rename(model.current!.host, 'Study');
        expect(model.current!.host.label, 'Study');
        model.delete(false);
        model.delete(true);
        await model.sendTextOrEnter();
        await until(() => b.frames.length == 3);
        expect(b.frames.first['mode'], 'backspace');
        expect(b.frames[1]['mode'], 'clear');
        expect(b.frames.last['type'], 'press_enter');
        expect(pc.frames, isEmpty);
        await model.select(code);
        model.textController.text = '测试输入';
        expect(await model.sendTextOrEnter(), true);
        expect(pc.frames.single['content'], '测试输入');
        expect(b.frames.length, 3);
      } finally {
        await b.close();
      }
    });
    test('forget disconnects a PC, selects the next and persists removal',
        () async {
      final second = Stub('222222222222');
      await second.start();
      try {
        expect(await model.pair(second.host), true);
        await until(() =>
            model.current?.host.pin == second.key &&
            model.current?.ready == true);
        model.textController.text = '尚未发送';
        expect(await model.forget(second.key), true);
        expect(model.peers.containsKey(second.key), false);
        expect(model.current?.host.pin, code);
        expect(model.textController.text, isEmpty);
        await until(() => second.clients.isEmpty);
        final prefs = await SharedPreferences.getInstance();
        final saved = jsonDecode(prefs.getString('saved_servers_v2')!) as List;
        expect(saved.length, 1);
        expect((saved.single as Map)['device_id'], code);
        expect(prefs.getString('active_device_id'), code);
        expect(await model.forget(code), true);
        expect(model.current, isNull);
        expect(model.peers, isEmpty);
        final restored = AddressBook(prefs)..read();
        expect(restored.entries, isEmpty);
        expect(restored.active, isNull);
      } finally {
        await second.close();
      }
    });
    test('uncertain write retries with the identical ID', () async {
      pc.lost = true;
      model.textController.text = 'draft';
      expect(await model.sendTextOrEnter(), false);
      expect(model.textController.text, 'draft');
      pc.lost = false;
      expect(await model.sendTextOrEnter(), true);
      expect(pc.frames.first, pc.frames.last);
    });
    test('recall and revise uses sync', () async {
      model.textController.text = 'first';
      await model.sendTextOrEnter();
      model.recall();
      expect(model.textController.text, 'first');
      model.textController.text = 'second';
      await model.sendTextOrEnter();
      expect(pc.frames.last['undo_text'], 'first');
    });
    test('IME composition never transmits unfinished text', () async {
      await model.toggleAutoSend();
      model.textController.value = const TextEditingValue(
          text: 'ni', composing: TextRange(start: 0, end: 2));
      await Future<void>.delayed(const Duration(milliseconds: 600));
      expect(pc.frames, isEmpty);
      model.textController.text = '你';
      await until(() => model.textController.text.isEmpty);
      expect(pc.frames.single['content'], '你');
    });
    test('fallback route becomes first choice', () async {
      final target = Host(code, pc.server.port, ['127.0.0.2', '127.0.0.1']);
      expect(await model.pair(target), true);
      await until(() => model.isConnected);
      expect(model.current!.host.routes.first, '127.0.0.1');
    });
  });
}
