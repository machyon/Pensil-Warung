import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../data/repositories/broadcaster_repository.dart';
import '../../domain/broadcast.dart';
import '../core/format.dart';
import '../core/theme.dart';
import '../core/widgets/app_card.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';
import '../core/widgets/category_icon.dart';
import '../core/widgets/error_view.dart';
import 'broadcast_detail_view_model.dart';
import 'broadcast_draft.dart';
import 'broadcast_widgets.dart';
import 'siaran_view_model.dart';
import '../../data/api_error_text.dart';
import '../core/l10n.dart';

/// [21] Terjadwal (also Dibatalkan) and [22] Terkirim: one page, chosen by `effective_status`.
class BroadcastDetailScreen extends StatelessWidget {
  const BroadcastDetailScreen({super.key, required this.id});

  final int id;

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => BroadcastDetailViewModel(c.read<BroadcasterRepository>(), c.read<SiaranViewModel>(), id)..load(),
        child: const _Page(),
      );
}

class _Page extends StatelessWidget {
  const _Page();

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<BroadcastDetailViewModel>();
    final b = vm.item;
    return Scaffold(
      body: SafeArea(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          SiaranHeader(
            title: context.tr('Detail siaran', 'Broadcast details'),
            subtitle: b == null
                ? ' '
                : context.tr(
                    '${b.status == 'sent' ? 'Dikirim' : 'Dibuat'} oleh ${b.createdByName ?? 'penyiar'} · ${wibRelative(b.status == 'sent' ? b.shownAt : _created(b))}',
                    '${b.status == 'sent' ? 'Sent' : 'Created'} by ${b.createdByName ?? 'broadcaster'} · ${wibRelative(b.status == 'sent' ? b.shownAt : _created(b))}'),
            onBack: () => context.pop(),
          ),
          Expanded(
            child: b == null
                ? (vm.error != null ? ErrorView(error: vm.error!, onRetry: vm.load) : const Center(child: CircularProgressIndicator()))
                : _Body(b: b, notEditable: vm.error),
          ),
          if (b != null) _Actions(b: b, vm: vm),
        ]),
      ),
    );
  }

  DateTime _created(Broadcast b) => b.createdAt ?? b.shownAt;
}

class _Body extends StatelessWidget {
  const _Body({required this.b, this.notEditable});

  final Broadcast b;
  final Object? notEditable;

  @override
  Widget build(BuildContext context) {
    final count = context.select<SiaranViewModel, int>((v) => v.recipientCount);
    final scheduled = b.status == 'scheduled', cancelled = b.status == 'cancelled';
    return ListView(padding: const EdgeInsets.fromLTRB(16, 4, 16, 16), children: [
      if (notEditable != null) ...[
        Container(
          padding: const EdgeInsets.all(14),
          decoration: BoxDecoration(color: context.colors.errorBg, borderRadius: BorderRadius.circular(16)),
          child: Text(errorText(notEditable!, en: appEnglish), style: appText(14, weight: FontWeight.w700, color: context.colors.error)),
        ),
        const SizedBox(height: 12),
      ],
      AppCard(
        padding: const EdgeInsets.fromLTRB(20, 18, 20, 20),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          _Pill(
            icon: scheduled ? Icons.schedule_rounded : cancelled ? Icons.cancel_outlined : Icons.check_rounded,
            label: scheduled
                ? context.tr('Terjadwal', 'Scheduled')
                : cancelled
                    ? context.tr('Dibatalkan', 'Cancelled')
                    : context.tr('Terkirim', 'Sent'),
            fg: scheduled ? context.colors.onAccent : cancelled ? context.colors.error : context.colors.ink,
            bg: scheduled ? context.colors.accent : cancelled ? context.colors.errorBg : context.colors.chip,
          ),
          const SizedBox(height: 12),
          Text(cancelled ? context.tr('Tidak akan dikirim', 'Will not be sent') : '${wibRelative(b.shownAt)} WIB',
              style: appText(26, weight: FontWeight.w800, letterSpacing: -0.4).copyWith(height: 32 / 26)),
          const SizedBox(height: 4),
          Text(
            scheduled
                ? context.tr('Terkirim ${untilText(b.shownAt, long: true)}', 'Sends in ${untilText(b.shownAt, long: true).replaceFirst(RegExp(r' left$'), '')}')
                : cancelled
                    ? context.tr(
                        'Dibatalkan oleh ${b.cancelledByName ?? 'penyiar'}, ${b.cancelledAt == null ? '' : wibRelative(b.cancelledAt!).toLowerCase()}',
                        'Cancelled by ${b.cancelledByName ?? 'broadcaster'}, ${b.cancelledAt == null ? '' : wibRelative(b.cancelledAt!).toLowerCase()}')
                    : context.tr('Sudah dikirim ke semua pengguna', 'Already sent to all users'),
            style: appText(15, weight: FontWeight.w600, color: context.colors.label),
          ),
          const SizedBox(height: 12),
          Divider(height: 1, color: context.colors.border),
          const SizedBox(height: 12),
          Row(children: [
            Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(color: context.colors.chip, borderRadius: BorderRadius.circular(12)),
              child: Icon(Icons.groups_outlined, size: 20, color: context.colors.label),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(context.tr('Semua pengguna', 'All users'), style: appText(15, weight: FontWeight.w700)),
                Text(context.tr('${groupedDigits(count)} akun', count == 1 ? '1 account' : '${groupedDigits(count)} accounts'), style: appText(14, color: context.colors.label)),
              ]),
            ),
          ]),
        ]),
      ),
      Padding(
        padding: const EdgeInsets.fromLTRB(4, 16, 4, 8),
        child: _Muted(context.tr('Pesan', 'Message')),
      ),
      AppCard(
        padding: const EdgeInsets.all(20),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            CategoryBadge(b.category),
            const SizedBox(width: 12),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
              decoration: BoxDecoration(color: context.colors.chip, borderRadius: BorderRadius.circular(12)),
              child: Text(categoryText(context, b.category), style: appText(13, weight: FontWeight.w700, color: context.colors.label)),
            ),
          ]),
          const SizedBox(height: 12),
          Text(b.title, style: appText(20, weight: FontWeight.w800, letterSpacing: -0.3).copyWith(height: 26 / 20)),
          const SizedBox(height: 12),
          Text(b.summary, style: appText(15, weight: FontWeight.w600).copyWith(height: 22 / 15)),
          if ((b.body ?? '').isNotEmpty) ...[
            const SizedBox(height: 12),
            Text(b.body!, style: appText(15, color: context.colors.label).copyWith(height: 22 / 15)),
          ],
        ]),
      ),
      if (b.status == 'sent')
        Padding(
          padding: const EdgeInsets.fromLTRB(4, 12, 4, 0),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Icon(Icons.lock_outline_rounded, size: 18, color: context.colors.muted),
            const SizedBox(width: 8),
            Expanded(
              child: Text(context.tr('Siaran yang sudah terkirim tidak bisa diubah atau ditarik. Untuk meralat, kirim siaran baru.',
                  'A broadcast that has been sent cannot be edited or recalled. To correct it, send a new broadcast.'),
                  style: appText(13, weight: FontWeight.w600, color: context.colors.muted).copyWith(height: 18 / 13)),
            ),
          ]),
        ),
    ]);
  }
}

class _Muted extends StatelessWidget {
  const _Muted(this.text);

  final String text;

  @override
  Widget build(BuildContext context) => Text(text, style: appText(13, weight: FontWeight.w600, color: context.colors.muted));
}

class _Pill extends StatelessWidget {
  const _Pill({required this.icon, required this.label, required this.fg, required this.bg});

  final IconData icon;
  final String label;
  final Color fg;
  final Color bg;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.fromLTRB(10, 6, 12, 6),
        decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(14)),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Icon(icon, size: 18, color: fg),
          const SizedBox(width: 6),
          Text(label, style: appText(14, weight: FontWeight.w800, color: fg)),
        ]),
      );
}

class _Actions extends StatelessWidget {
  const _Actions({required this.b, required this.vm});

  final Broadcast b;
  final BroadcastDetailViewModel vm;

  @override
  Widget build(BuildContext context) {
    final scheduled = b.status == 'scheduled';
    return Container(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
      decoration: BoxDecoration(color: context.colors.surface, border: Border(top: BorderSide(color: context.colors.border))),
      child: Row(children: [
        if (scheduled) ...[
          SizedBox(
            width: 136,
            child: Semantics(
              button: true,
              child: Material(
                color: context.colors.surface,
                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(18), side: BorderSide(color: context.colors.error)),
                child: InkWell(
                  borderRadius: BorderRadius.circular(18),
                  onTap: vm.running ? null : () => _cancel(context),
                  child: SizedBox(
                    height: 56,
                    child: Center(child: Text(context.tr('Batalkan', 'Cancel'), style: appText(17, weight: FontWeight.w700, color: context.colors.error))),
                  ),
                ),
              ),
            ),
          ),
          const SizedBox(width: 12),
          Expanded(child: PrimaryButton(label: context.tr('Ubah', 'Edit'), onPressed: () => _edit(context))),
        ] else
          Expanded(child: PrimaryButton(label: context.tr('Buat siaran baru', 'Create new broadcast'), onPressed: () => _new(context))),
      ]),
    );
  }

  void _new(BuildContext context) {
    context.read<BroadcastDraft>().reset();
    context.go('/tulis');
  }

  void _edit(BuildContext context) {
    context.read<BroadcastDraft>().startEdit(b);
    context.go('/tulis');
  }

  Future<void> _cancel(BuildContext context) async {
    final count = context.read<SiaranViewModel>().recipientCount;
    final ok = await showAppSheet<bool>(
      context,
      builder: (context) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Text(context.tr('Batalkan siaran ini?', 'Cancel this broadcast?'), style: appText(22, weight: FontWeight.w800, letterSpacing: -0.3)),
        const SizedBox(height: 12),
        Text(context.tr('Siaran tidak akan dikirim ke ${groupedDigits(count)} pengguna. Kalau ingin mengirimnya nanti, kamu perlu membuatnya lagi.',
            'The broadcast will not be sent to ${count == 1 ? '1 user' : '${groupedDigits(count)} users'}. To send it later, you will need to create it again.'),
            style: appText(15, color: context.colors.label).copyWith(height: 22 / 15)),
        const SizedBox(height: 18),
        Row(children: [
          SizedBox(width: 120, child: SecondaryButton(label: context.tr('Kembali', 'Back'), onPressed: () => Navigator.pop(context, false))),
          const SizedBox(width: 12),
          Expanded(child: DangerButton(label: context.tr('Ya, batalkan', 'Yes, cancel'), onPressed: () => Navigator.pop(context, true))),
        ]),
      ]),
    );
    if (ok != true || !context.mounted) return;
    if (await vm.cancel() && context.mounted) context.pop(); // gone from Terjadwal
  }
}
