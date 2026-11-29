import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/l10n.dart';
import '../core/theme.dart';
import '../core/widgets/app_card.dart';
import 'catat_view_model.dart';

/// [14] "Baru saja disimpan" card and the day line under it.
class SavedCardView extends StatelessWidget {
  const SavedCardView({super.key, required this.saved});

  final SavedCard saved;

  @override
  Widget build(BuildContext context) {
    final tx = saved.tx;
    final today = saved.today;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AppCard(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(children: [
                Container(
                  width: 32,
                  height: 32,
                  decoration: BoxDecoration(color: context.colors.accent, shape: BoxShape.circle),
                  child: Icon(Icons.check_rounded, size: 20, color: context.colors.onAccent),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Text(context.tr('Baru saja disimpan', 'Just saved'), style: appText(16, weight: FontWeight.w800)),
                    Text('${wibTime(tx.occurredAt)} · ${tx.items.length} ${context.tr('barang', tx.items.length == 1 ? 'item' : 'items')}',
                        style: appText(13, color: context.colors.muted)),
                  ]),
                ),
                Text(rupiah(tx.total), style: appText(20, weight: FontWeight.w800)),
              ]),
              const SizedBox(height: 10),
              Text(tx.summary, style: appText(15, color: context.colors.label)),
              const SizedBox(height: 6),
              InkWell(
                onTap: () {
                  ScaffoldMessenger.of(context).hideCurrentSnackBar(); // its Urungkan would cover the next screen's buttons
                  context.push('/transaksi/${tx.id}');
                },
                child: SizedBox(
                  width: double.infinity,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(vertical: 8),
                    child: Text(context.tr('Lihat atau ubah', 'View or edit'), style: appText(14, weight: FontWeight.w700)),
                  ),
                ),
              ),
            ],
          ),
        ),
        if (today != null)
          Padding(
            padding: const EdgeInsets.fromLTRB(8, 12, 8, 0),
            child: Text(
                context.tr('Hari ini: ${today.count} transaksi · ${rupiah(today.revenue)}',
                    'Today: ${today.count} ${today.count == 1 ? 'transaction' : 'transactions'} ·${rupiah(today.revenue)}'),
                style: appText(14, weight: FontWeight.w600, color: context.colors.muted)),
          ),
      ],
    );
  }
}
