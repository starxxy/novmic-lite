// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'dart:convert';
import 'package:shared_preferences/shared_preferences.dart';

typedef Json = Map<String, dynamic>;

bool isLanAddress(String value) {
  final parts = value.split('.');
  if (parts.length != 4 ||
      parts.any((p) =>
          !RegExp(r'^(0|[1-9][0-9]{0,2})$').hasMatch(p) ||
          int.parse(p) > 255)) {
    return false;
  }
  final a = int.parse(parts.first), b = int.parse(parts[1]);
  return a == 10 ||
      (a == 192 && b == 168) ||
      (a == 172 && b >= 16 && b < 32) ||
      (a == 169 && b == 254) ||
      (a == 100 && b >= 64 && b <= 127);
}

class Host {
  Host(this.pin, this.port, this.routes, {this.name = '', this.alias = ''});
  final String pin;
  final int port;
  final List<String> routes;
  String name, alias;
  String get label =>
      [alias, name, routes.first].firstWhere((s) => s.trim().isNotEmpty);
  factory Host.scan(String raw) {
    if (raw.length > 4096) throw const FormatException();
    final obj = jsonDecode(raw);
    if (obj is! Json || obj['v'] != 1 || obj['type'] != 'novmic_lite') {
      throw const FormatException();
    }
    return Host.parse(obj);
  }
  factory Host.parse(Json data, {bool loopback = false}) {
    final key = data['device_id'];
    final number = int.tryParse('${data['port']}') ?? 0;
    final extra = data['ips'];
    final valid = [data['ip'], if (extra is List) ...extra]
        .whereType<String>()
        .where((v) => isLanAddress(v) || (loopback && v == '127.0.0.1'))
        .toSet()
        .take(16)
        .toList();
    if (valid.isEmpty ||
        number < 1 ||
        number > 65535 ||
        key is! String ||
        !RegExp(r'^\d{12}$').hasMatch(key)) throw const FormatException();
    String field(String k) => data[k] is String ? data[k] as String : '';
    return Host(key, number, valid,
        name: field('name'), alias: field('custom_name'));
  }
  Json toJson() => {
        'ip': routes.first,
        'ips': routes,
        'device_id': pin,
        'port': port,
        'name': name,
        'custom_name': alias,
        'schema_version': 1,
        'os': 'Windows'
      };
}

class AddressBook {
  AddressBook(this.storage);
  final SharedPreferences storage;
  final entries = <String, Host>{};
  String? active;
  void read() {
    for (final slot in ['saved_servers_v2', 'saved_server']) {
      final raw = storage.get(slot);
      if (raw is! String) continue;
      try {
        final value = jsonDecode(raw);
        for (final record
            in (value is List ? value : [value]).whereType<Json>()) {
          try {
            final host = Host.parse(record);
            entries.putIfAbsent(host.pin, () => host);
          } on FormatException {
            continue;
          }
        }
      } on FormatException {
        continue;
      }
    }
    final selected = storage.get('active_device_id');
    active = entries[selected]?.pin ?? entries.keys.firstOrNull;
  }

  void add(Host host) {
    final old = entries[host.pin];
    if (old != null) {
      host.alias = old.alias;
      if (host.name.isEmpty) host.name = old.name;
      host.routes.addAll(old.routes
          .where((a) => !host.routes.contains(a))
          .take(16 - host.routes.length)
          .toList());
    }
    entries[host.pin] = host;
  }

  Host? remove(String pin) {
    final removed = entries.remove(pin);
    if (active == pin) active = entries.keys.firstOrNull;
    return removed;
  }

  Future<void> persist() async {
    final selected = entries[active];
    await storage.setString(
        'saved_servers_v2', jsonEncode(entries.values.toList()));
    if (selected == null) {
      await storage.remove('active_device_id');
      await storage.remove('saved_server');
    } else {
      await Future.wait([
        storage.setString('active_device_id', selected.pin),
        storage.setString('saved_server', jsonEncode(selected))
      ]);
    }
  }
}
