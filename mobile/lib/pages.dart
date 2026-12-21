// Copyright © 2026 9hao.maker. See LICENSE.txt.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'log.dart';
import 'workspace.dart';

Future<bool> confirmHost(
    BuildContext context, Host host, Workspace desk) async {
  if (desk.current == null || desk.peers.containsKey(host.pin)) return true;
  return await showDialog<bool>(
          context: context,
          builder: (ctx) => AlertDialog(
                  title: const Text('切换到新电脑？'),
                  content: Text('连接到 ${host.label} 后，原来的电脑仍会保留。'),
                  actions: [
                    TextButton(
                        onPressed: () => Navigator.pop(ctx, false),
                        child: const Text('取消')),
                    FilledButton(
                        onPressed: () => Navigator.pop(ctx, true),
                        child: const Text('切换'))
                  ])) ??
      false;
}

class Manual extends StatefulWidget {
  const Manual(this.desk, {super.key});
  final Workspace desk;
  @override
  State<Manual> createState() => _ManualState();
}

class _ManualState extends State<Manual> {
  late String ip = widget.desk.current?.host.routes.first ?? '';
  late String port = '${widget.desk.current?.host.port ?? 9757}';
  String pin = '', error = '';
  bool busy = false;
  Future<void> connect() async {
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      error = '';
    });
    try {
      final host = Host.parse({
        'ip': ip.trim(),
        'port': port.trim(),
        'device_id': pin.replaceAll(' ', '')
      });
      if (!await confirmHost(context, host, widget.desk) || !mounted) return;
      final success = await widget.desk.pair(host);
      if (!mounted || success == null) return;
      if (success) {
        Navigator.pop(context);
        return;
      }
      error = '连接失败，请检查地址和配对码';
    } on FormatException {
      AppLog.warn('pair', 'manual input is invalid');
      error = '请输入局域网 IPv4、有效端口和 12 位配对码';
    } finally {
      if (mounted) {
        setState(() {
          busy = false;
        });
      }
    }
  }

  Widget item(String title, String value, ValueChanged<String> update,
          {bool address = false}) =>
      Padding(
          padding: const EdgeInsets.only(top: 14),
          child: TextFormField(
              initialValue: value,
              enabled: !busy,
              keyboardType: address
                  ? const TextInputType.numberWithOptions(decimal: true)
                  : TextInputType.number,
              onChanged: update,
              autocorrect: false,
              enableSuggestions: false,
              decoration: InputDecoration(labelText: title)));
  @override
  Widget build(BuildContext context) => AlertDialog(
          scrollable: true,
          title: const Text('手动连接'),
          content: Column(mainAxisSize: MainAxisSize.min, children: [
            item('电脑 IP 地址', ip, (s) => ip = s, address: true),
            item('端口', port, (s) => port = s),
            item('12 位配对码', pin, (s) => pin = s),
            if (error.isNotEmpty)
              Text(error, style: const TextStyle(color: Colors.red))
          ]),
          actions: [
            TextButton(
                onPressed: busy ? null : () => Navigator.pop(context),
                child: const Text('取消')),
            FilledButton(
                onPressed: busy ? null : connect,
                child: Text(busy ? '验证中…' : '连接'))
          ]);
}

class About extends StatelessWidget {
  const About({super.key});
  @override
  Widget build(BuildContext context) {
    Widget document(String name, String file) => ListTile(
        title: Text(name),
        trailing: const Icon(Icons.chevron_right),
        onTap: () async {
          final text = await rootBundle.loadString('assets/$file.txt');
          if (context.mounted) {
            Navigator.push(
                context,
                MaterialPageRoute<void>(
                    builder: (_) => Scaffold(
                        appBar: AppBar(title: Text(name)),
                        body: SafeArea(
                            child: SingleChildScrollView(
                                padding: const EdgeInsets.all(20),
                                child: SelectableText(text,
                                    style: const TextStyle(height: 1.65)))))));
          }
        });
    return Scaffold(
        appBar: AppBar(title: const Text('关于 novmic Lite')),
        body: SafeArea(
            child: ListView(padding: const EdgeInsets.all(16), children: [
          Center(child: Image.asset('assets/mark.png', width: 76)),
          const SizedBox(height: 12),
          const Center(
              child: Text('novmic Lite  3.0.6',
                  style: TextStyle(fontSize: 21, fontWeight: FontWeight.bold))),
          const SizedBox(height: 6),
          const Text('© 2026 9hao.maker  ·  GitHub @starxxy',
              textAlign: TextAlign.center),
          const SizedBox(height: 20),
          const Text('个人非商业使用免费。商用须事先取得书面授权。分享和二次创作请保留署名、来源和许可，并注明修改。',
              style: TextStyle(height: 1.6)),
          const SizedBox(height: 10),
          const Text('仅限可信局域网。文字以明文传输，请勿分享配对码。相机和相册中的二维码在本机识别。',
              style: TextStyle(height: 1.6)),
          const SizedBox(height: 16),
          Card(
              elevation: 0,
              child: Column(children: [
                ListTile(
                    title: const Text('运行日志'),
                    trailing: const Icon(Icons.chevron_right),
                    onTap: () => Navigator.push(
                        context,
                        MaterialPageRoute<void>(
                            builder: (_) => const Logs()))),
                document('软件使用许可', 'LICENSE'),
                document('扫码组件 ZXing', 'ZXing'),
                document('Android 依赖声明', 'Android'),
                document('Flutter 许可', 'Flutter'),
                ListTile(
                    title: const Text('其他开源许可'),
                    trailing: const Icon(Icons.chevron_right),
                    onTap: () => showLicensePage(
                        context: context,
                        applicationName: 'novmic Lite',
                        applicationVersion: '3.0.6'))
              ]))
        ])));
  }
}

class Logs extends StatefulWidget {
  const Logs({super.key});
  @override
  State<Logs> createState() => _LogsState();
}

class _LogsState extends State<Logs> {
  List<String> lines = const [];
  bool loading = true;

  @override
  void initState() {
    super.initState();
    load();
  }

  Future<void> load() async {
    if (!mounted) return;
    setState(() => loading = true);
    final value = await AppLog.recent();
    if (!mounted) return;
    setState(() {
      lines = value;
      loading = false;
    });
  }

  Future<void> copy() async {
    await Clipboard.setData(
        ClipboardData(text: lines.isEmpty ? '暂无日志' : lines.join('\n')));
    if (mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text('已复制日志')));
    }
  }

  Future<void> clear() async {
    await AppLog.clear();
    await load();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
      appBar: AppBar(title: const Text('运行日志'), actions: [
        IconButton(
            onPressed: load,
            tooltip: '刷新',
            icon: const Icon(Icons.refresh))
      ]),
      body: SafeArea(
          child: Column(children: [
        Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
            child: Align(
                alignment: Alignment.centerLeft,
                child: SelectableText(
                    AppLog.filePath ?? '本机暂不支持写入日志文件',
                    style: const TextStyle(
                        fontSize: 12, color: Color(0xff4c6179))))),
        Expanded(
            child: loading
                ? const Center(child: CircularProgressIndicator())
                : lines.isEmpty
                    ? const Center(child: Text('暂无日志'))
                    : SingleChildScrollView(
                        padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
                        child: SelectableText(lines.join('\n'),
                            style: const TextStyle(
                                fontFamily: 'monospace',
                                fontSize: 12,
                                height: 1.45)))),
        Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 12),
            child: Row(children: [
              Expanded(
                  child: OutlinedButton.icon(
                      onPressed: lines.isEmpty ? null : copy,
                      icon: const Icon(Icons.copy),
                      label: const Text('复制日志'))),
              const SizedBox(width: 10),
              Expanded(
                  child: OutlinedButton.icon(
                      onPressed: clear,
                      icon: const Icon(Icons.delete_outline),
                      label: const Text('清空')))
            ]))
      ])));
}
