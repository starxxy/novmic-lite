// Copyright © 2026 9hao.maker. See LICENSE.txt.
part of 'channel.dart';

// The receiver uses the same fixed port for UDP discovery and TCP sessions.
// A reply is only a hint. Channel persists it after the WebSocket handshake.
class LanDiscovery {
  LanDiscovery({this.broadcast});
  final String Function()? broadcast;
  static const port = 9757;
  RawDatagramSocket? _socket;
  int _generation = 0;

  static String request(String pin, String nonce) =>
      'NML1:$nonce:${signMessage(pin, 'discover:phone:$nonce')}';

  static String? verify(
      Host host, String nonce, String address, int sourcePort, List<int> data) {
    if (sourcePort != port || !isLanAddress(address)) {
      return null;
    }
    final proof = signMessage(host.pin, 'discover:pc:$nonce:$port');
    final expected = 'NML1:$port:$proof';
    if (data.length != expected.length) return null;
    var diff = 0;
    for (var i = 0; i < expected.length; i++) {
      diff |= expected.codeUnitAt(i) ^ data[i];
    }
    return diff == 0 ? address : null;
  }

  void cancel() {
    _generation++;
    _socket?.close();
    _socket = null;
  }

  Future<String?> find(Host host) async {
    if (host.port != port) return null;
    final generation = _generation;
    RawDatagramSocket? socket;
    try {
      final udp =
          socket = await RawDatagramSocket.bind(InternetAddress.anyIPv4, 0);
      if (generation != _generation) return null;
      _socket = udp;
      udp.broadcastEnabled = true;
      udp.writeEventsEnabled = false;
      final nonce = ticket();
      final packet = ascii.encode(request(host.pin, nonce));
      final target = broadcast?.call() ?? '255.255.255.255';
      udp.send(packet, InternetAddress(target), port);
      final result = Completer<String?>();
      udp.listen((event) {
        if (event != RawSocketEvent.read || result.isCompleted) return;
        final reply = udp.receive();
        if (reply == null) return;
        final ip =
            verify(host, nonce, reply.address.address, reply.port, reply.data);
        if (ip != null) result.complete(ip);
      }, onError: (Object _) {
        if (!result.isCompleted) result.complete(null);
      }, onDone: () {
        if (!result.isCompleted) result.complete(null);
      });
      return await result.future
          .timeout(const Duration(milliseconds: 400), onTimeout: () => null);
    } on SocketException {
      // Broadcast may be unavailable on guest Wi-Fi or while switching networks.
      return null;
    } finally {
      if (_socket == socket) _socket = null;
      socket?.close();
    }
  }
}
