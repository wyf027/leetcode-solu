import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:image_picker/image_picker.dart';
import 'package:share_plus/share_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import 'api.dart';
import 'model.dart' as model;
import 'ui.dart';

class UploadControl extends StatefulWidget {
  const UploadControl({
    super.key,
    required this.api,
    required this.customerId,
    required this.label,
    required this.onChanged,
    this.onBusy,
    this.imageOnly = false,
    this.multiple = false,
    this.required = false,
    this.enabled = true,
  });
  final OaiApi api;
  final String customerId;
  final String label;
  final ValueChanged<List<model.Json>> onChanged;
  final ValueChanged<bool>? onBusy;
  final bool imageOnly;
  final bool multiple;
  final bool required;
  final bool enabled;

  @override
  State<UploadControl> createState() => _UploadControlState();
}

class _UploadControlState extends State<UploadControl> {
  final _files = <model.Json>[];
  bool _busy = false;
  String? _error;

  Future<void> _pick(
    FormFieldState<List<model.Json>> field, {
    bool pictures = false,
    bool camera = false,
  }) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    widget.onBusy?.call(true);
    try {
      if (camera) {
        final image = await ImagePicker().pickImage(
          source: ImageSource.camera,
          imageQuality: 90,
          maxWidth: 2600,
        );
        if (image != null) {
          await _upload(field, image.name, await image.readAsBytes());
        }
      } else {
        final result = await FilePicker.platform.pickFiles(
          type: FileType.custom,
          allowedExtensions: widget.imageOnly || pictures
              ? const ['jpg', 'jpeg', 'png']
              : const [
                  'jpg',
                  'jpeg',
                  'png',
                  'pdf',
                  'zip',
                  'txt',
                  'csv',
                  'docx',
                  'xlsx',
                  'pptx',
                ],
          allowMultiple: widget.multiple,
          withData: true,
        );
        for (final file in result?.files ?? <PlatformFile>[]) {
          if (!mounted) return;
          final bytes = file.bytes;
          if (bytes == null) throw ApiError('无法读取所选文件');
          await _upload(field, file.name, bytes);
        }
      }
    } catch (error) {
      if (mounted) setState(() => _error = errorMessage(error));
    } finally {
      if (mounted) {
        setState(() => _busy = false);
        widget.onBusy?.call(false);
      }
    }
  }

  Future<void> _upload(
    FormFieldState<List<model.Json>> field,
    String name,
    Uint8List bytes,
  ) async {
    if (bytes.isEmpty || bytes.length > 10 * 1024 * 1024) {
      throw ApiError('文件不能为空，且每份不得超过 10 MB');
    }
    final file = await widget.api.upload(widget.customerId, name, bytes);
    if (!mounted) return;
    if (model.text(file['id']).isEmpty) throw ApiError('服务未返回附件编号，请重新上传');
    setState(() {
      if (!widget.multiple) _files.clear();
      _files.add(file);
    });
    final current = List<model.Json>.of(_files);
    field.didChange(current);
    widget.onChanged(current);
  }

  void _remove(FormFieldState<List<model.Json>> field, model.Json file) {
    setState(() => _files.remove(file));
    final current = List<model.Json>.of(_files);
    field.didChange(current);
    widget.onChanged(current);
  }

  @override
  Widget build(BuildContext context) => FormField<List<model.Json>>(
    initialValue: const [],
    validator: (_) =>
        widget.required && _files.isEmpty ? '请上传${widget.label}' : null,
    builder: (field) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          '${widget.label}${widget.required ? ' *' : ''}',
          style: const TextStyle(fontWeight: FontWeight.w600),
        ),
        const SizedBox(height: 5),
        Wrap(
          spacing: 6,
          runSpacing: 4,
          children: [
            OutlinedButton.icon(
              onPressed: _busy || !widget.enabled
                  ? null
                  : () => _pick(field, pictures: true),
              icon: const Icon(Icons.image_outlined, size: 17),
              label: Text(
                widget.imageOnly ? (_files.isEmpty ? '上传图片' : '替换图片') : '图片',
              ),
            ),
            if (!widget.imageOnly)
              OutlinedButton.icon(
                onPressed: _busy || !widget.enabled ? null : () => _pick(field),
                icon: const Icon(Icons.attach_file_outlined, size: 17),
                label: const Text('文件'),
              ),
            if (!kIsWeb &&
                (defaultTargetPlatform == TargetPlatform.android ||
                    defaultTargetPlatform == TargetPlatform.iOS))
              OutlinedButton.icon(
                onPressed: _busy || !widget.enabled
                    ? null
                    : () => _pick(field, camera: true),
                icon: const Icon(Icons.photo_camera_outlined, size: 17),
                label: const Text('拍照'),
              ),
          ],
        ),
        if (_busy) const LinearProgressIndicator(),
        for (final file in _files)
          Row(
            children: [
              const Icon(
                Icons.insert_drive_file_outlined,
                size: 17,
                color: brand,
              ),
              const SizedBox(width: 7),
              Expanded(
                child: Text(
                  model.text(file['name']),
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              IconButton(
                tooltip: '移除附件',
                onPressed: _busy || !widget.enabled
                    ? null
                    : () => _remove(field, file),
                icon: const Icon(Icons.close, size: 17),
              ),
            ],
          ),
        if (field.hasError || _error != null)
          Text(
            field.errorText ?? _error!,
            style: const TextStyle(color: brand, fontSize: 12),
          ),
        if (widget.imageOnly)
          const Text(
            'JPG 或 PNG，每张不超过 10 MB',
            style: TextStyle(color: muted, fontSize: 11),
          ),
      ],
    ),
  );
}

class FileThumbnail extends StatefulWidget {
  const FileThumbnail({
    super.key,
    required this.api,
    required this.customerId,
    required this.id,
  });
  final OaiApi api;
  final String customerId;
  final String id;

  @override
  State<FileThumbnail> createState() => _FileThumbnailState();
}

class _FileThumbnailState extends State<FileThumbnail> {
  late Future<Download> _file = widget.api.download(
    widget.customerId,
    widget.id,
  );

  @override
  void didUpdateWidget(FileThumbnail oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.id != widget.id ||
        oldWidget.customerId != widget.customerId) {
      _file = widget.api.download(widget.customerId, widget.id);
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<Download>(
    future: _file,
    builder: (context, snapshot) {
      if (!snapshot.hasData) {
        return Glyph(
          snapshot.hasError
              ? Icons.broken_image_outlined
              : Icons.image_outlined,
          size: 45,
        );
      }
      final file = snapshot.data!;
      return ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 120, maxHeight: 120),
        child: Image.memory(
          file.bytes,
          fit: BoxFit.contain,
          errorBuilder: (_, _, _) =>
              const Glyph(Icons.broken_image_outlined, size: 45),
        ),
      );
    },
  );
}

Future<void> showFile(
  BuildContext context,
  OaiApi api,
  String customerId,
  String id,
  String label,
) => showDialog<void>(
  context: context,
  builder: (context) =>
      _FileDialog(api: api, customerId: customerId, id: id, label: label),
);

class _FileDialog extends StatefulWidget {
  const _FileDialog({
    required this.api,
    required this.customerId,
    required this.id,
    required this.label,
  });
  final OaiApi api;
  final String customerId;
  final String id;
  final String label;

  @override
  State<_FileDialog> createState() => _FileDialogState();
}

class _FileDialogState extends State<_FileDialog> {
  late final Future<Download> _file = widget.api.download(
    widget.customerId,
    widget.id,
  );

  Future<void> _export(Download file) async {
    try {
      if (kIsWeb) {
        final path = widget.api.customer(
          widget.customerId,
          '/files/${Uri.encodeComponent(widget.id)}',
        );
        if (!await launchUrl(widget.api.uri(path))) throw ApiError('无法打开该附件');
      } else {
        final render = context.findRenderObject();
        await Share.shareXFiles(
          [XFile.fromData(file.bytes, mimeType: file.type)],
          fileNameOverrides: [file.name],
          sharePositionOrigin: render is RenderBox
              ? render.localToGlobal(Offset.zero) & render.size
              : null,
        );
      }
    } catch (error) {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(errorMessage(error))));
      }
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<Download>(
    future: _file,
    builder: (context, snapshot) {
      final file = snapshot.data;
      return AlertDialog(
        title: Text(file?.name ?? widget.label),
        content: SizedBox(
          width: 420,
          height: file?.type.startsWith('image/') == true ? 325 : 100,
          child: snapshot.hasError
              ? ErrorCard(errorMessage(snapshot.error!))
              : file == null
              ? const Busy()
              : file.type.startsWith('image/')
              ? InteractiveViewer(
                  child: Image.memory(
                    file.bytes,
                    fit: BoxFit.contain,
                    errorBuilder: (_, _, _) => const EmptyPanel('图片无法显示'),
                  ),
                )
              : Center(child: Text('${(file.bytes.length / 1024).ceil()} KB')),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('关闭'),
          ),
          if (file != null)
            FilledButton.tonal(
              onPressed: () => _export(file),
              child: Text(kIsWeb ? '打开原文件' : '导出附件'),
            ),
        ],
      );
    },
  );
}
