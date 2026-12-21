// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'dart:async';
import 'dart:ui' show PlatformDispatcher;
import 'log.dart';
import 'workspace.dart';
import 'pages.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await AppLog.init();
  FlutterError.onError = (details) {
    AppLog.error(
        'ui', '${details.exception.runtimeType} ${details.stack ?? ''}');
    FlutterError.presentError(details);
  };
  PlatformDispatcher.instance.onError = (error, stack) {
    AppLog.error('app', 'unhandled ${error.runtimeType}');
    return true;
  };
  runApp(const LiteApp());
}

const blue = Color(0xff0967d6);
const ink = Color(0xff182a43);
const mist = Color(0xfff3f6fa);

class LiteApp extends StatelessWidget {
  const LiteApp({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
      title: 'novmic Lite',
      debugShowCheckedModeBanner: false,
      locale: const Locale('zh', 'CN'),
      supportedLocales: const [Locale('zh', 'CN')],
      localizationsDelegates: GlobalMaterialLocalizations.delegates,
      theme: ThemeData(
          useMaterial3: true,
          scaffoldBackgroundColor: mist,
          colorScheme: ColorScheme.fromSeed(seedColor: blue)
              .copyWith(primary: blue, surface: Colors.white, onSurface: ink),
          appBarTheme:
              const AppBarTheme(backgroundColor: mist, foregroundColor: ink),
          inputDecorationTheme:
              const InputDecorationTheme(border: OutlineInputBorder()),
          filledButtonTheme: FilledButtonThemeData(
              style: FilledButton.styleFrom(
                  shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(15))))),
      home: const Pad());
}

class Pad extends StatefulWidget {
  const Pad({super.key});
  @override
  State<Pad> createState() => _PadState();
}

class _PadState extends State<Pad> with WidgetsBindingObserver {
  static const _network = MethodChannel('novmic/network');
  final desk = Workspace();
  final focus = FocusNode();
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _network.setMethodCallHandler((call) async {
      if (call.method == 'changed' || call.method == 'bound') {
        desk.networkChanged(call.arguments as String?,
            initial: call.method == 'bound');
      }
    });
    unawaited(desk.initialize().catchError((error, stack) {
      AppLog.error('storage', 'initialize failed ${error.runtimeType}');
      if (mounted) alert('本地数据读取失败，请重试');
    }));
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) =>
      desk.lifecycle(state);
  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _network.setMethodCallHandler(null);
    desk.dispose();
    focus.dispose();
    super.dispose();
  }

  void alert(String text) {
    if (mounted) {
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(text)));
    }
  }

  Future<void> submit() async {
    if (desk.composing) {
      alert('请先确认输入法候选字');
      return;
    }
    HapticFeedback.lightImpact();
    if (!await desk.sendTextOrEnter() && mounted) {
      alert('发送失败，请检查连接');
    }
    if (mounted) focus.requestFocus();
  }

  Future<void> link([String? method]) async {
    focus.unfocus();
    if (method == null) {
      await showDialog<void>(context: context, builder: (_) => Manual(desk));
      return;
    }
    if (!desk.beginScan()) return;
    Future<bool?>? verification;
    try {
      final text =
          await const MethodChannel('novmic/scan').invokeMethod<String>(method);
      if (text == null || !mounted) return;
      if (text.isEmpty) {
        AppLog.warn('pair', 'scan returned no data');
        alert('未识别到配对码，请检查相机/相册权限，或使用手动输入');
        return;
      }
      final host = Host.scan(text);
      final ok = await confirmHost(context, host, desk);
      if (!mounted || !ok) return;
      alert('正在验证电脑…');
      verification = desk.pair(host);
    } on FormatException {
      AppLog.warn('pair', 'scanned pairing data is invalid');
      alert('配对二维码无效，请扫描电脑上“配对手机”页面的二维码');
    } on MissingPluginException {
      AppLog.warn('pair', 'scan plugin unavailable');
      alert('扫码功能暂不可用，请手动输入');
    } on PlatformException catch (error) {
      AppLog.warn('pair', 'scan unavailable code=${error.code}');
      alert('无法打开相机或相册，请手动输入');
    } finally {
      desk.finishScan();
    }
    final paired = await verification;
    if (paired != null) {
      alert(paired ? '配对成功' : '连接失败，请确认电脑端已启动，且手机与电脑在同一局域网');
    }
  }

  Future<void> rename(Host h) async {
    var text = h.label;
    final value = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
                title: const Text('编辑电脑名称'),
                content: TextFormField(
                    initialValue: text,
                    autofocus: true,
                    maxLength: 32,
                    onChanged: (s) => text = s),
                actions: [
                  TextButton(
                      onPressed: () => Navigator.pop(ctx),
                      child: const Text('取消')),
                  FilledButton(
                      onPressed: () => Navigator.pop(ctx, text.trim()),
                      child: const Text('保存'))
                ]));
    if (mounted && value != null) await desk.rename(h, value);
  }

  Future<void> manage(Channel pc) async {
    focus.unfocus();
    final action = await showModalBottomSheet<String>(
        context: context,
        showDragHandle: true,
        builder: (ctx) => SafeArea(
                child: Column(mainAxisSize: MainAxisSize.min, children: [
              ListTile(
                  leading: const Icon(Icons.computer),
                  title: Text(pc.host.label, overflow: TextOverflow.ellipsis),
                  subtitle: Text('${pc.host.routes.first}:${pc.host.port}')),
              ListTile(
                  leading: const Icon(Icons.edit_outlined),
                  title: const Text('重命名'),
                  onTap: () => Navigator.pop(ctx, 'rename')),
              ListTile(
                  leading: const Icon(Icons.delete_forever_outlined,
                      color: Color(0xffb33425)),
                  title: const Text('删除此电脑',
                      style: TextStyle(color: Color(0xffb33425))),
                  onTap: () => Navigator.pop(ctx, 'delete')),
              const SizedBox(height: 8)
            ])));
    if (!mounted) return;
    if (action == 'rename') await rename(pc.host);
    if (action == 'delete') await removeComputer(pc);
  }

  Future<void> removeComputer(Channel pc) async {
    final label = pc.host.label;
    final confirmed = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
                title: const Text('删除这台电脑？'),
                content: Text('将从本机删除“$label”，并断开与它的连接。电脑端配对码不会改变。'),
                actions: [
                  TextButton(
                      onPressed: () => Navigator.pop(ctx, false),
                      child: const Text('取消')),
                  FilledButton(
                      style: FilledButton.styleFrom(
                          backgroundColor: const Color(0xffb33425)),
                      onPressed: () => Navigator.pop(ctx, true),
                      child: const Text('删除'))
                ]));
    if (!mounted || confirmed != true) return;
    final removed = await desk.forget(pc.host.pin);
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(removed ? '已删除电脑“$label”' : '这台电脑已被删除')));
  }

  Future<void> options() async {
    focus.unfocus();
    final pick = await showModalBottomSheet<String>(
        context: context,
        isScrollControlled: true,
        showDragHandle: true,
        useSafeArea: true,
        builder: (ctx) {
          Widget entry(String id, IconData icon, String title) => ListTile(
              leading: Icon(icon),
              title: Text(title),
              onTap: () => Navigator.pop(ctx, id));
          return SafeArea(
              child: ListenableBuilder(
                  listenable: desk,
                  builder: (_, __) => SingleChildScrollView(
                          child:
                              Column(mainAxisSize: MainAxisSize.min, children: [
                        entry('refresh', Icons.refresh, '重新连接'),
                        entry('recall', Icons.undo, '撤回上次输入'),
                        SwitchListTile(
                            value: desk.auto,
                            onChanged: (_) => desk.toggleAutoSend(),
                            title: const Text('自动发送'),
                            subtitle: const Text('停止输入后将文字发到电脑')),
                        SwitchListTile(
                            value: desk.enter,
                            onChanged: (_) => desk.toggleAutoEnter(),
                            title: const Text('自动回车'),
                            subtitle: const Text('电脑确认写入后再按回车')),
                        entry('camera', Icons.qr_code_scanner, '扫码连接'),
                        entry('image', Icons.image_outlined, '从相册识别配对码'),
                        entry('manual', Icons.dialpad, '手动输入 IP'),
                        entry('logs', Icons.article_outlined, '运行日志'),
                        entry('about', Icons.info_outline, '关于 novmic Lite'),
                        const SizedBox(height: 8)
                      ]))));
        });
    if (!mounted) return;
    switch (pick) {
      case 'refresh':
        desk.refresh();
      case 'recall':
        desk.recall();
        focus.requestFocus();
      case 'camera':
      case 'image':
        await link(pick);
      case 'manual':
        await link();
      case 'logs':
        await Navigator.push(
            context, MaterialPageRoute<void>(builder: (_) => const Logs()));
      case 'about':
        await Navigator.push(
            context, MaterialPageRoute<void>(builder: (_) => const About()));
    }
  }

  Widget computer(Channel pc) {
    final selected = desk.current == pc;
    return Padding(
        padding: const EdgeInsets.only(right: 8),
        child: GestureDetector(
            onLongPress: () => manage(pc),
            child: InputChip(
                selected: selected,
                showCheckmark: false,
                selectedColor: const Color(0xffdfeeff),
                side: BorderSide(
                    color: selected
                        ? const Color(0xffc8e0ff)
                        : const Color(0xffd7dfe9)),
                avatar: Icon(Icons.computer,
                    color: pc.ready ? Colors.green : Colors.blueGrey, size: 18),
                label: ConstrainedBox(
                    constraints: BoxConstraints(
                        maxWidth: MediaQuery.sizeOf(context).width * .37),
                    child:
                        Text(pc.host.label, overflow: TextOverflow.ellipsis)),
                onPressed: () => desk.select(pc.host.pin),
                deleteIcon: const Icon(Icons.more_vert, size: 18),
                deleteButtonTooltipMessage: '管理电脑',
                onDeleted: () => manage(pc))));
  }

  @override
  Widget build(BuildContext context) => Scaffold(
      body: SafeArea(
          child: ListenableBuilder(
              listenable: desk,
              builder: (_, __) {
                final active = desk.current,
                    ready = active?.ready == true,
                    waiting = active?.phase == Phase.dialing;
                final state = ready
                    ? '已连接'
                    : waiting
                        ? '正在连接…'
                        : desk.isConnected
                            ? '同步暂停'
                            : '未连接';
                return LayoutBuilder(builder: (ctx, box) {
                  final short = box.maxHeight < 310,
                      small = box.maxHeight < 214;
                  final zoom = MediaQuery.textScalerOf(context).scale(14) / 14;
                  final menu = IconButton(
                      onPressed: options,
                      tooltip: '更多功能',
                      icon: const Icon(Icons.more_horiz));
                  return Padding(
                      padding: EdgeInsets.fromLTRB(14, short ? 4 : 14, 14, 10),
                      child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            if (!short)
                              Row(children: [
                                Expanded(
                                    child: Column(
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        children: [
                                      const FittedBox(
                                          fit: BoxFit.scaleDown,
                                          child: Text('novmic Lite',
                                              style: TextStyle(
                                                  fontSize: 24,
                                                  fontWeight: FontWeight.w700,
                                                  letterSpacing: -.6))),
                                      const SizedBox(height: 3),
                                      Row(children: [
                                        Icon(Icons.circle,
                                            size: 9,
                                            color: ready
                                                ? const Color(0xff20aa75)
                                                : waiting
                                                    ? Colors.orange
                                                    : Colors.blueGrey),
                                        const SizedBox(width: 6),
                                        Flexible(
                                            child: Text(state,
                                                style: const TextStyle(
                                                    color: Color(0xff4c6179),
                                                    fontSize: 13)))
                                      ])
                                    ])),
                                IconButton(
                                    tooltip: '手动输入 IP',
                                    onPressed: () => link(),
                                    icon: const Icon(Icons.dialpad_rounded)),
                                menu
                              ]),
                            if (!small)
                              SizedBox(
                                  height: short ? 50 : 64,
                                  child: Row(children: [
                                    Expanded(
                                        child: ListView(
                                            scrollDirection: Axis.horizontal,
                                            children: [
                                          ...desk.peers.values.map(computer),
                                          ActionChip(
                                              label: const Text('扫码连接'),
                                              avatar: const Icon(Icons.add,
                                                  size: 18, color: blue),
                                              onPressed: () => link('camera'))
                                        ])),
                                    if (short) menu
                                  ])),
                            Expanded(
                                child: TextField(
                                    controller: desk.textController,
                                    focusNode: focus,
                                    expands: true,
                                    maxLines: null,
                                    textAlignVertical: TextAlignVertical.top,
                                    textInputAction: TextInputAction.send,
                                    onSubmitted: (_) => submit(),
                                    style: const TextStyle(
                                        fontSize: 17, height: 1.5),
                                    decoration: InputDecoration(
                                        hintText: '输入文字或使用语音…',
                                        hintStyle: const TextStyle(
                                            fontSize: 15,
                                            color: Color(0xff8595a9)),
                                        filled: true,
                                        fillColor: Colors.white,
                                        isDense: true,
                                        contentPadding:
                                            EdgeInsets.all(small ? 8 : 15),
                                        enabledBorder: OutlineInputBorder(
                                            borderRadius:
                                                BorderRadius.circular(17),
                                            borderSide: const BorderSide(
                                                color: Color(0xffdae2ed))),
                                        focusedBorder: OutlineInputBorder(
                                            borderRadius:
                                                BorderRadius.circular(17),
                                            borderSide: const BorderSide(
                                                color: blue, width: 1.4))))),
                            if (desk.warning && !small)
                              const Padding(
                                  padding: EdgeInsets.only(top: 6),
                                  child: Text('电脑未确认，已保留草稿。请检查输入位置。',
                                      maxLines: 2,
                                      overflow: TextOverflow.ellipsis,
                                      style: TextStyle(
                                          fontSize: 12,
                                          color: Color(0xffb33425)))),
                            SizedBox(height: small ? 4 : 10),
                            SizedBox(
                                height: small ? 42 : 50,
                                child: Row(
                                    crossAxisAlignment:
                                        CrossAxisAlignment.stretch,
                                    children: [
                                      Expanded(
                                          child: TextButton.icon(
                                              style: TextButton.styleFrom(
                                                  padding: EdgeInsets.zero,
                                                  backgroundColor:
                                                      Colors.white),
                                              onPressed: ready
                                                  ? () => desk.delete(false)
                                                  : null,
                                              onLongPress: ready
                                                  ? () {
                                                      HapticFeedback
                                                          .heavyImpact();
                                                      desk.delete(true);
                                                    }
                                                  : null,
                                              icon: const Icon(
                                                  Icons.delete_outline),
                                              label: Text(zoom > 1.35 ||
                                                      small ||
                                                      box.maxWidth < 310
                                                  ? ''
                                                  : '删除'))),
                                      const SizedBox(width: 10),
                                      Expanded(
                                          flex: 2,
                                          child: FilledButton.icon(
                                              style: FilledButton.styleFrom(
                                                  padding: EdgeInsets.zero),
                                              onPressed: ready ? submit : null,
                                              icon: const Icon(
                                                  Icons.arrow_upward),
                                              label: const Text('发送'))),
                                      if (small) menu
                                    ]))
                          ]));
                });
              })));
}
