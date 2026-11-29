import 'package:material_ui/material_ui.dart';
import '../core/l10n.dart';

import '../core/theme.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';

enum PhotoSource { camera, gallery, remove }

/// [21] FotoPilih. Null when dismissed or "Batal".
Future<PhotoSource?> showPhotoPickSheet(BuildContext context, {required String name, required bool hasPhoto}) {
  return showAppSheet<PhotoSource>(
    context,
    builder: (context) => Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(context.tr('Foto $name', 'Photo of $name'), style: appText(20, weight: FontWeight.w800)),
        const SizedBox(height: 4),
        Text(context.tr('Foto dipotong jadi kotak.', 'Photos are cropped to a square.'),
            style: appText(14, color: context.colors.muted)),
        const SizedBox(height: 20),
        PrimaryButton(
            label: context.tr('Ambil foto', 'Take photo'), onPressed: () => Navigator.pop(context, PhotoSource.camera)),
        const SizedBox(height: 10),
        SecondaryButton(
            label: context.tr('Pilih dari galeri', 'Choose from gallery'),
            onPressed: () => Navigator.pop(context, PhotoSource.gallery)),
        if (hasPhoto) ...[
          const SizedBox(height: 10),
          TextButton(
            onPressed: () => Navigator.pop(context, PhotoSource.remove),
            child: Text(context.tr('Hapus foto', 'Remove photo'),
                style: appText(16, weight: FontWeight.w700, color: context.colors.error)),
          ),
        ],
        const SizedBox(height: 4),
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(context.tr('Batal', 'Cancel'),
              style: appText(16, weight: FontWeight.w700, color: context.colors.muted)),
        ),
      ],
    ),
  );
}
