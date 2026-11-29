import 'package:material_ui/material_ui.dart';

import '../../catat/summary.dart';
import '../core/format.dart';
import '../core/l10n.dart';
import '../core/theme.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';

/// [12] CatatKonfirmasi. True for "Simpan semua".
Future<bool> showConfirmSheet(BuildContext context, ConfirmSummary s, {required int lineCount}) async {
  final ok = await showAppSheet<bool>(context, builder: (context) {
    return ConstrainedBox(
      constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.8),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(context.tr('Simpan catatan ini?', 'Save these notes?'), style: appText(22, weight: FontWeight.w800, letterSpacing: -0.4)),
          const SizedBox(height: 4),
          Text('$lineCount ${context.tr('baris', 'lines')} · ${wibDateShort(DateTime.now())}', style: appText(14, color: context.colors.muted)),
          const SizedBox(height: 12),
          Flexible(
            child: SingleChildScrollView(
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                if (s.sales.isNotEmpty)
                  _Section(context.tr('Jualan', 'Sales'),
                      context.tr('${s.items} barang, ${s.portions} porsi', '${s.items} items, ${s.portions} portions'), right: rupiah(s.total)),
                for (final n in s.newProducts)
                  _Section(context.tr('Barang baru', 'New item'),
                      context.tr('${n.name}, ${rupiah(n.price)}, stok ${n.stock}', '${n.name}, ${rupiah(n.price)}, stock ${n.stock}')),
                for (final c in s.priceChanges)
                  _Section(context.tr('Ubah harga', 'Change price'),
                      context.tr('${c.name}, ${rupiah(c.oldPrice)} jadi ${rupiah(c.newPrice)}', '${c.name}, ${rupiah(c.oldPrice)} to ${rupiah(c.newPrice)}')),
                for (final r in s.restocks)
                  _Section(context.tr('Stok masuk', 'Stock in'), r.name, right: '+${r.quantity}'),
                for (final o in s.stockOuts)
                  _Section(context.tr('Stok keluar', 'Stock out'),
                      '${o.name}${o.reason == null ? '' : ', ${o.reason}'}. ${context.tr('Tidak masuk Total', 'Not counted in Total')}',
                      right: '−${o.quantity}'),
                for (final d in s.deletions)
                  _Section(context.tr('Hapus barang', 'Delete item'),
                      context.tr('${d.name}, sisa stok ${d.remainingStock}', '${d.name}, ${d.remainingStock} left in stock'),
                      warning: context.tr(d.warning,
                          '${d.name} will disappear from Products and this cannot be undone. Its sales history stays.')),
              ]),
            ),
          ),
          const SizedBox(height: 16),
          SecondaryButton(label: context.tr('Periksa lagi', 'Review again'), onPressed: () => Navigator.pop(context, false)),
          const SizedBox(height: 10),
          PrimaryButton(label: context.tr('Simpan semua', 'Save all'), onPressed: () => Navigator.pop(context, true)),
        ],
      ),
    );
  });
  return ok ?? false;
}

class _Section extends StatelessWidget {
  const _Section(this.title, this.text, {this.right, this.warning});

  final String title, text;
  final String? right, warning;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(vertical: 10),
      decoration: BoxDecoration(border: Border(top: BorderSide(color: context.colors.border))),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(title.toUpperCase(), style: appText(12, weight: FontWeight.w700, color: context.colors.muted, letterSpacing: 0.4)),
              Text(text, style: appText(16, weight: FontWeight.w700)),
              if (warning != null)
                Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: Text(warning!, style: appText(13, weight: FontWeight.w600, color: context.colors.error)),
                ),
            ]),
          ),
          if (right != null) Text(right!, style: appText(16, weight: FontWeight.w800)),
        ],
      ),
    );
  }
}
