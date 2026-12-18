// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'package:crypto/crypto.dart';
import 'devices.dart';

String ticket() {
  final random = Random.secure();
  return base64UrlEncode(List<int>.generate(24, (_) => random.nextInt(256)));
}

String signMessage(String key, String body) =>
    Hmac(sha256, utf8.encode(key)).convert(utf8.encode(body)).toString();

class Pairing {
  String? _expected;
  String answer(String pin, Json hello) {
    final salt = hello['nonce'];
    if (salt is! String ||
        salt.isEmpty ||
        salt.length > 128 ||
        _expected != null) throw const FormatException();
    final id = ticket();
    _expected = signMessage(pin, 'pc:$id');
    return jsonEncode({
      'type': 'pair',
      'proof': signMessage(pin, 'phone:$salt'),
      'client_nonce': id
    });
  }

  bool verify(Json frame) {
    final expected = _expected, actual = frame['proof'];
    _expected = null;
    if (expected == null ||
        actual is! String ||
        actual.length != expected.length) return false;
    int diff = 0;
    for (int i = 0; i < actual.length; i++) {
      diff |= expected.codeUnitAt(i) ^ actual.codeUnitAt(i);
    }
    return diff == 0;
  }
}

enum Phase { offline, dialing, online }

// One socket and one outstanding write per computer. Retiring a session closes
// its stream, even when the connection finishes after a lifecycle transition.
class Channel {
  Channel(this.host, this.changed, this.timeout);
  final Host host;
  void Function() changed;
  final Duration timeout;
  Phase phase = Phase.offline;
  bool enabled = false;
  bool get ready => phase == Phase.online && enabled;
  int _version = 0, _failures = 0;
  HttpClient? _client;
  WebSocket? _connection;
  Timer? _retry;
  ({String id, Completer<bool?> result})? _request;
  void _disconnect() {
    _connection?.close();
    _connection = null;
    _client?.close(force: true);
    _client = null;
    final job = _request;
    _request = null;
    if (job != null && !job.result.isCompleted) job.result.complete(null);
    enabled = false;
  }

  void stop() {
    _version++;
    _retry?.cancel();
    _disconnect();
    phase = Phase.offline;
  }

  Future<bool> start({bool once = false}) async {
    stop();
    final version = _version;
    phase = Phase.dialing;
    changed();
    for (final ip in host.routes.toList()) {
      if (version != _version) return false;
      final client = HttpClient()
        ..connectionTimeout = const Duration(seconds: 3)
        ..findProxy = (_) => 'DIRECT';
      _client = client;
      try {
        final address = Uri(scheme: 'ws', host: ip, port: host.port, path: '/');
        final ws =
            await WebSocket.connect(address.toString(), customClient: client)
                .timeout(const Duration(seconds: 4));
        if (version != _version) {
          await ws.close();
          return false;
        }
        _connection = ws;
        final stream = StreamIterator<dynamic>(ws);
        Future<Json> next(String type) async {
          if (!await stream.moveNext().timeout(const Duration(seconds: 4)) ||
              version != _version) throw const FormatException();
          final item = _decode(stream.current);
          if (item['type'] != type) throw const FormatException();
          return item;
        }

        final auth = Pairing();
        ws.add(auth.answer(host.pin, await next('challenge')));
        final hello = await next('connected');
        if (!auth.verify(hello) || hello['text_receipts'] != true) {
          throw const FormatException();
        }
        if (version != _version) return false;
        host.routes
          ..remove(ip)
          ..insert(0, ip);
        if (hello['name'] is String) host.name = hello['name'] as String;
        ws.pingInterval = const Duration(seconds: 15);
        enabled = hello['sync_enabled'] != false;
        phase = Phase.online;
        _failures = 0;
        changed();
        unawaited(_receive(stream, version, once));
        return true;
      } catch (_) {
        if (version != _version) return false;
        _disconnect();
      }
    }
    _dropped(version, once);
    return false;
  }

  Json _decode(dynamic raw) {
    if (raw is! String || raw.length > 8192) throw const FormatException();
    return jsonDecode(raw) as Json;
  }

  void _dropped(int version, bool once) {
    if (version != _version) return;
    stop();
    if (!once) {
      _retry = Timer(
          Duration(seconds: min(30, 1 << min(5, _failures++))), () => start());
    }
    changed();
  }

  Future<void> _receive(
      StreamIterator<dynamic> stream, int version, bool once) async {
    try {
      while (await stream.moveNext() && version == _version) {
        final data = _decode(stream.current);
        switch (data['type']) {
          case 'ack':
            final job = _request;
            if (job != null &&
                data['request_id'] == job.id &&
                data['success'] is bool &&
                !job.result.isCompleted) {
              job.result.complete(data['success'] as bool);
            }
          case 'sync_state':
          case 'sync_disabled':
          case 'pong':
            enabled = data['type'] != 'sync_disabled' &&
                data['sync_enabled'] != false;
            changed();
        }
      }
    } catch (_) {/* The connection is discarded below. */} finally {
      _dropped(version, once);
      await stream.cancel();
    }
  }

  bool send(Json data) {
    if (!ready || _connection?.readyState != WebSocket.open) return false;
    try {
      _connection!.add(jsonEncode(data));
      return true;
    } catch (_) {
      return false;
    }
  }

  Future<bool?> write(Json data) async {
    if (_request != null) return false;
    final job = (id: data['request_id'] as String, result: Completer<bool?>());
    _request = job;
    try {
      if (!send(data)) return false;
      return await job.result.future.timeout(timeout, onTimeout: () => null);
    } finally {
      if (_request == job) _request = null;
    }
  }
}
