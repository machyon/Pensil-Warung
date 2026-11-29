import 'package:material_ui/material_ui.dart';

import '../../data/api_exception.dart';
import '../../data/repositories/transaction_repository.dart';
import '../../domain/transaction.dart';
import '../core/format.dart';
import '../core/theme.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';
import '../../data/api_error_text.dart';
import '../core/l10n.dart';

enum VoidResult { voided, alreadyVoided }

/// Day revenue after voiding [tx]'s total.
int revenueAfterVoid(int dayRevenue, int total) => dayRevenue - total;

/// [17] `TransaksiBatal`. Pops `VoidResult.voided` once the sale is voided.
Future<VoidResult?> showVoidSheet(BuildContext context, TransactionRepository repo, Transaction tx) =>
    showAppSheet<VoidResult>(context, builder: (_) => _VoidSheet(repo: repo, tx: tx));

class _VoidSheet extends StatefulWidget {
  const _VoidSheet({required this.repo, required this.tx});
  final TransactionRepository repo;
  final Transaction tx;

  @override
  State<_VoidSheet> createState() => _VoidSheetState();
}

class _VoidSheetState extends State<_VoidSheet> {
  int? _dayRevenue;
  bool _busy = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    widget.repo.day(wibIsoDate(widget.tx.occurredAt), limit: 1).then((p) {
      if (mounted) setState(() => _dayRevenue = p.day?.revenue);
    }, onError: (_) {}); // the before/after line is a nicety
  }

  Future<void> _confirm() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      await widget.repo.voidTransaction(widget.tx.id);
      if (mounted) Navigator.pop(context, VoidResult.voided);
    } on ApiException catch (e) {
      if (!mounted) return;
      if (e.code == 'already_voided') return Navigator.pop(context, VoidResult.alreadyVoided);
      setState(() {
        _busy = false;
        _error = errorText(e, en: appEnglish);
      });
    } on NetworkException catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _error = errorText(e, en: appEnglish);
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tx = widget.tx;
    final back = tx.items.where((i) => i.productId != null).toList();
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(context.tr('Batalkan transaksi ini?', 'Void this transaction?'), style: appText(22, weight: FontWeight.w800, letterSpacing: -0.4)),
        Text(context.isEn ? '${rupiah(tx.total)} · ${tx.items.length} ${tx.items.length == 1 ? 'item' : 'items'} · ${wibTime(tx.occurredAt)}' : '${rupiah(tx.total)} · ${tx.items.length} barang · ${wibTime(tx.occurredAt)}', style: appText(14, color: context.colors.muted)),
        const SizedBox(height: 16),
        Container(
          decoration: BoxDecoration(color: context.colors.paper, borderRadius: BorderRadius.circular(20)),
          child: Column(children: [
            if (_dayRevenue != null)
              _line(
                context.tr('Jualan hari ini', "Today's sales"),
                before: rupiah(_dayRevenue!),
                after: rupiah(revenueAfterVoid(_dayRevenue!, tx.total)),
                first: true,
              ),
            for (final (i, it) in back.indexed)
              _line(context.tr('Stok ${it.name} kembali', '${it.name} stock restored'), after: '+${it.quantity}', first: i == 0 && _dayRevenue == null),
          ]),
        ),
        const SizedBox(height: 16),
        Text.rich(
          TextSpan(children: [
            TextSpan(text: context.tr('Tetap terlihat di Histori dengan tanda ', 'Stays visible in History with the label ')),
            TextSpan(text: context.tr('Dibatalkan', 'Voided'), style: appText(13, weight: FontWeight.w800)),
            TextSpan(text: context.tr(', tapi tidak dihitung lagi.', ', but is no longer counted.')),
          ]),
          style: appText(13, color: context.colors.label),
        ),
        if (_error != null) ...[
          const SizedBox(height: 12),
          Text(_error!, style: appText(14, weight: FontWeight.w600, color: context.colors.error)),
        ],
        const SizedBox(height: 16),
        Row(children: [
          Expanded(flex: 10, child: SecondaryButton(label: context.tr('Kembali', 'Back'), onPressed: _busy ? null : () => Navigator.pop(context))),
          const SizedBox(width: 12),
          Expanded(flex: 13, child: DangerButton(label: context.tr('Ya, batalkan', 'Yes, void'), onPressed: _confirm, busy: _busy)),
        ]),
      ],
    );
  }

  Widget _line(String label, {String? before, required String after, bool first = false}) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
        decoration: BoxDecoration(border: first ? null : Border(top: BorderSide(color: context.colors.border))),
        child: Row(children: [
          Expanded(child: Text(label, style: appText(14, weight: FontWeight.w700))),
          if (before != null) ...[
            Text(before, style: appText(14, weight: FontWeight.w600, color: context.colors.muted).copyWith(decoration: TextDecoration.lineThrough)),
            Padding(padding: EdgeInsets.symmetric(horizontal: 6), child: Icon(Icons.arrow_forward, size: 16, color: context.colors.muted)),
          ],
          Text(after, style: appText(15, weight: FontWeight.w800)),
        ]),
      );
}
