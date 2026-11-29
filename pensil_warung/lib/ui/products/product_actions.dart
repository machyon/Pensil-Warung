import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/repositories/product_repository.dart';
import '../../domain/product.dart';
import '../core/theme.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';
import 'package:provider/provider.dart';
import '../../data/api_error_text.dart';
import '../core/l10n.dart';

/// [20] ProdukHapus. Pops to the list once the product is deleted.
Future<void> confirmDeleteProduct(BuildContext context, Product p, {int? sold}) async {
  final repo = context.read<ProductRepository>();
  final router = GoRouter.of(context);
  final messenger = ScaffoldMessenger.of(context);
  final ok = await showAppSheet<bool>(
    context,
    builder: (context) => Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Container(
              width: 48,
              height: 48,
              decoration: BoxDecoration(color: context.colors.errorBg, shape: BoxShape.circle),
              child: Icon(Icons.delete_outline_rounded, color: context.colors.error),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(context.tr('Hapus ${p.name}?', 'Delete ${p.name}?'),
                      style: appText(22, weight: FontWeight.w800, letterSpacing: -0.4)),
                  const SizedBox(height: 4),
                  Text(
                      context.tr('Tidak bisa dicatat lagi di Catat. Sisa stok ${p.stock} ikut terhapus.',
                          'It can no longer be logged in Log. The remaining ${p.stock} in stock is deleted too.'),
                      style: appText(14, color: context.colors.label)),
                ],
              ),
            ),
          ],
        ),
        if (sold != null && sold > 0) ...[
          const SizedBox(height: 16),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
            decoration: BoxDecoration(color: context.colors.paper, borderRadius: BorderRadius.circular(16)),
            child: Text(
                context.tr('$sold jualan bulan ini tetap ada di Histori dan Laporan Analitik.',
                    '$sold sales this month stay in History and the Analytics Report.'),
                style: appText(13, weight: FontWeight.w600)),
          ),
        ],
        const SizedBox(height: 20),
        Row(
          children: [
            Expanded(
                flex: 10,
                child: SecondaryButton(
                    label: context.tr('Batal', 'Cancel'), onPressed: () => Navigator.pop(context, false))),
            const SizedBox(width: 12),
            Expanded(
                flex: 13,
                child: DangerButton(
                    label: context.tr('Ya, hapus', 'Yes, delete'), onPressed: () => Navigator.pop(context, true))),
          ],
        ),
      ],
    ),
  );
  if (ok != true) return;
  try {
    await repo.delete(p.id);
    router.pop();
  } catch (e) {
    messenger.showSnackBar(SnackBar(content: Text(errorText(e, en: appEnglish))));
  }
}
