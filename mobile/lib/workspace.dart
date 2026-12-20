// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'dart:async';
import 'package:flutter/widgets.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'channel.dart';
import 'devices.dart';
import 'log.dart';
export 'channel.dart';
export 'devices.dart';

// IMEs may submit a cleared composing buffer in multiple updates. Suppress
// automatic delivery briefly. A partial new phrase still gets its own timer.
class EchoWindow {
  final Stopwatch clock = Stopwatch();
  String _phrase = '';
  void arm(String value) {
    _phrase = value;
    clock
      ..reset()
      ..start();
  }

  void reset() {
    clock.stop();
    _phrase = '';
  }

  int delay(String text) {
    if (text.isEmpty ||
        !_phrase.startsWith(text) ||
        clock.elapsedMilliseconds >= 850) {
      reset();
      return 0;
    }
    if (text == _phrase) {
      reset();
      return -1;
    }
    return 850 - clock.elapsedMilliseconds;
  }
}

class Workspace extends ChangeNotifier {
  Workspace(
      {this.allowLoopback = false, this.timeout = const Duration(seconds: 5)}) {
    textController.addListener(_changed);
  }
  final Duration timeout;
  final bool allowLoopback;
  final textController = TextEditingController();
  final peers = <String, Channel>{};
  final _echo = EchoWindow();
  final _history = <({String pin, String body, String id})>[];
  int _cursor = 0, _revision = 0;
  bool auto = true, enter = false, warning = false;
  bool _disposed = false, _visible = true, _internal = false;
  AddressBook? _saved;
  Channel? _pending;
  Timer? _debounce;
  Future<bool>? _flight;
  Json? _unsure;
  String? _owner;
  String _previous = '', _baseId = '';
  String _snapshot = '';
  bool _wasComposing = false;
  Channel? get current => peers[_saved?.active];
  bool get isConnected => current?.phase == Phase.online;
  bool get _live => _visible && !_disposed;
  bool get composing =>
      textController.value.isComposingRangeValid &&
      !textController.value.composing.isCollapsed;
  void _update() {
    if (!_disposed) notifyListeners();
  }

  Future<void> initialize() async {
    final settings = await SharedPreferences.getInstance();
    if (_disposed) return;
    final saved = AddressBook(settings)..read();
    _saved = saved;
    auto = settings.getBool('auto_send_enabled') ?? true;
    enter = settings.getBool('auto_enter_enabled') ?? false;
    AppLog.info('storage', 'loaded ${saved.entries.length} saved computers');
    for (final h in saved.entries.values) {
      _open(h);
    }
    _update();
  }

  void _open(Host h) {
    peers[h.pin]?.stop();
    final channel = Channel(h, () {
      if (!_disposed && peers[h.pin]?.ready == true) {
        unawaited(_saved!.persist());
      }
      _update();
    }, timeout);
    peers[h.pin] = channel;
    if (_live) unawaited(channel.start());
  }

  Future<bool> pair(Host h) async {
    final routes = h.routes.length;
    if (!_live || _saved == null) {
      AppLog.warn(
          'pair',
          'skipped: visible=$_visible disposed=$_disposed saved=${_saved != null}');
      return false;
    }
    _pending?.stop();
    final check = Channel(h, () {}, timeout);
    _pending = check;
    AppLog.info('pair', 'verify started routes=$routes port=${h.port}');
    try {
      final ok = await check
          .start(once: true)
          .timeout(const Duration(seconds: 16), onTimeout: () => false);
      if (!ok) {
        AppLog.warn('pair', 'verify failed routes=$routes port=${h.port}');
        return false;
      }
      if (!_live) {
        AppLog.warn('pair', 'verify interrupted: workspace left foreground');
        return false;
      }
      if (check != _pending) {
        AppLog.warn('pair', 'verify superseded by another request');
        return false;
      }
      _saved!.add(h);
      _open(h);
      await select(h.pin);
      AppLog.info('pair', 'success');
      return true;
    } finally {
      check.stop();
      if (_pending == check) _pending = null;
    }
  }

  @visibleForTesting
  Future<void> setManualServer(
      {required String ip, required String deviceId, required int port}) async {
    final h = Host.parse({'device_id': deviceId, 'port': port, 'ip': ip},
        loopback: allowLoopback);
    _saved!.add(h);
    _open(h);
    await select(h.pin);
  }

  Future<void> select(String pin) async {
    if (!peers.containsKey(pin)) return;
    _debounce?.cancel();
    _saved!.active = pin;
    if (_live && current!.phase == Phase.offline) refresh();
    _update();
    await _saved!.persist();
  }

  Future<void> rename(Host host, String alias) async {
    host.alias = alias.trim();
    _update();
    await _saved!.persist();
  }

  Future<bool> forget(String pin) async {
    final saved = _saved;
    if (saved == null ||
        (!saved.entries.containsKey(pin) && !peers.containsKey(pin))) {
      return false;
    }
    final wasCurrent = saved.active == pin;
    peers.remove(pin)?.stop();
    saved.remove(pin);
    if (wasCurrent) {
      _debounce?.cancel();
      _revision++;
      _owner = null;
      _previous = '';
      _baseId = '';
      _unsure = null;
      warning = false;
      _echo.reset();
      _history.removeWhere((item) => item.pin == pin);
      _cursor = _history.length - 1;
      _internal = true;
      textController.clear();
      _internal = false;
    }
    _update();
    await saved.persist();
    final next = current;
    if (_live && next != null && next.phase == Phase.offline) {
      unawaited(next.start());
    }
    return true;
  }

  void refresh() {
    if (_live) current?.start();
  }

  void lifecycle(AppLifecycleState value) {
    if (_disposed) return;
    if (value == AppLifecycleState.resumed) {
      AppLog.info('lifecycle', 'resumed');
      _visible = true;
      for (final c in peers.values) {
        if (c.phase == Phase.offline) unawaited(c.start());
      }
    } else if (value == AppLifecycleState.paused ||
        value == AppLifecycleState.detached) {
      AppLog.info('lifecycle', '${value.name}: pausing connections');
      _visible = false;
      _debounce?.cancel();
      _pending?.stop();
      _pending = null;
      for (final c in peers.values) {
        c.stop();
      }
    }
    _update();
  }

  Future<void> toggleAutoSend() async {
    auto = !auto;
    _schedule();
    _update();
    await _saved?.storage.setBool('auto_send_enabled', auto);
  }

  Future<void> toggleAutoEnter() async {
    enter = !enter;
    _schedule();
    _update();
    await _saved?.storage.setBool('auto_enter_enabled', enter);
  }

  void _changed() {
    final draft = textController.text;
    if (draft == _snapshot && composing == _wasComposing) return;
    _snapshot = draft;
    _wasComposing = composing;
    _debounce?.cancel();
    if (_internal || _disposed) return;
    if (draft.isEmpty) {
      _revision++;
      _owner = null;
      _previous = '';
      _baseId = '';
      _unsure = null;
      if (warning) {
        warning = false;
        _update();
      }
      return;
    }
    if (composing) return;
    final extra = _echo.delay(draft);
    if (extra < 0) {
      textController.clear();
      return;
    }
    _schedule(extra);
  }

  void _schedule([int hold = 0]) {
    _debounce?.cancel();
    final target = current;
    if (!_live ||
        !auto ||
        target == null ||
        !target.ready ||
        composing ||
        textController.text.trim().isEmpty ||
        _unsure != null) return;
    _debounce = Timer(Duration(milliseconds: (enter ? 1000 : 450) + hold), () {
      if (target != current || !auto || !_live || !target.ready) return;
      if (_flight == null) {
        _send(true);
      } else {
        _schedule();
      }
    });
  }

  void recall() {
    if (_flight != null || _unsure != null || _history.isEmpty) return;
    _debounce?.cancel();
    _echo.reset();
    final item = _history[_cursor];
    if (_cursor > 0) _cursor--;
    _previous = item.body;
    _baseId = item.id;
    _owner = item.pin;
    _internal = true;
    textController.value = TextEditingValue(
        text: item.body,
        selection: TextSelection.collapsed(offset: item.body.length));
    _internal = false;
  }

  bool delete(bool all) =>
      _flight == null &&
      _live &&
      current?.send(
              {'type': 'input_delete', 'mode': all ? 'clear' : 'backspace'}) ==
          true;
  Future<bool> sendTextOrEnter() => _send(false);
  Future<bool> _send(bool scheduled) {
    _debounce?.cancel();
    if (_flight != null) return _flight!;
    final pc = current;
    if (!_live || pc == null || !pc.ready || composing) {
      return Future.value(false);
    }
    final draft = textController.text;
    if (draft.isEmpty) {
      final sent = !scheduled && pc.send({'type': 'press_enter'});
      if (!sent) AppLog.warn('send', 'press_enter was not sent');
      return Future.value(sent);
    }
    if (draft.trim().isEmpty) return Future.value(false);
    final generation = _revision;
    return _flight = _post(pc, draft, generation, scheduled).then((ok) {
      if (!_disposed && generation == _revision) {
        warning = !ok;
        _update();
      }
      return ok;
    }).whenComplete(() {
      _flight = null;
    });
  }

  Future<bool> _post(
      Channel pc, String draft, int generation, bool scheduled) async {
    final pin = pc.host.pin;
    final withEnter = enter;
    bool unchanged() =>
        _live &&
        generation == _revision &&
        pc == current &&
        !composing &&
        draft == textController.text;
    if (_unsure != null && _owner != pin) return false;
    if (_owner != pin) {
      _owner = pin;
      _previous = '';
      _baseId = '';
    }
    Future<bool> step(Json command) async {
      final retry = _unsure;
      if (retry != null &&
          !command.entries.every((e) => retry[e.key] == e.value)) {
        AppLog.warn('delivery', 'retry state mismatch');
        return false;
      }
      final message =
          retry ?? {'request_id': ticket(), 'type': 'text', ...command};
      final ok = await pc.write(message);
      if (_disposed || generation != _revision) return false;
      _unsure = ok == null ? message : null;
      if (ok == true && command['send_mode'] != 'commit') {
        _previous = draft;
        _baseId = message['request_id'] as String;
      }
      return ok == true;
    }

    if (_previous != draft) {
      final replace = _previous.isNotEmpty;
      if (!await step({
        'send_mode': replace ? 'sync' : 'shadow',
        'auto_enter': false,
        'content': draft,
        if (replace) ...{'undo_text': _previous, 'base_id': _baseId}
      })) return false;
    }
    if (!unchanged() || (scheduled && !auto)) return true;
    if (withEnter && enter) {
      if (!await step({
        'send_mode': 'commit',
        'content': '',
        'auto_enter': true,
        'base_id': _baseId
      })) return false;
    } else if (_unsure != null) {
      return false;
    }
    if (unchanged()) {
      _history.add((pin: pin, body: draft, id: _baseId));
      if (_history.length > 20) _history.removeAt(0);
      _cursor = _history.length - 1;
      _echo.arm(draft);
      textController.clear();
    }
    return true;
  }

  @override
  void dispose() {
    _disposed = true;
    _debounce?.cancel();
    _pending?.stop();
    for (final pc in peers.values) {
      pc.stop();
    }
    textController.dispose();
    super.dispose();
  }
}
