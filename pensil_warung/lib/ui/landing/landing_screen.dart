import 'package:flutter_svg/flutter_svg.dart';
import 'package:go_router/go_router.dart';
import 'package:google_fonts/google_fonts.dart';
import 'package:material_ui/material_ui.dart';

import '../core/l10n.dart';
import '../core/theme.dart';
import '../core/widgets/buttons.dart';

/// [00] AppLanding. The example card is static artwork.
class LandingScreen extends StatelessWidget {
  const LandingScreen({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(24, 32, 24, 24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Center(
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    gradient: RadialGradient(
                        colors: [context.colors.accentGlow, context.colors.accentGlow.withAlpha(0)], stops: const [0.0, 0.7]),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.all(18),
                    child: SvgPicture.asset('assets/images/logo_pensil_warung.svg',
                        width: 84, height: 84, semanticsLabel: context.tr('Ikon Pensil Warung', 'Pensil Warung icon')),
                  ),
                ),
              ),
              const SizedBox(height: 4),
              Text('Pensil Warung',
                  textAlign: TextAlign.center, style: appText(20, weight: FontWeight.w800, letterSpacing: -0.3)),
              const SizedBox(height: 20),
              Text(context.tr('Catat jualan semudah menulis di buku', 'Log sales as easily as writing in a notebook'),
                  textAlign: TextAlign.center,
                  style: appText(31, weight: FontWeight.w800, letterSpacing: -0.8).copyWith(height: 37 / 31)),
              const SizedBox(height: 20),
              const _Example(),
              const SizedBox(height: 20),
              Text(context.tr('Gratis & Tanpa Iklan :)', 'Free & Ad-free :)'),
                  textAlign: TextAlign.center, style: appText(14, weight: FontWeight.w600, color: context.colors.label)),
              const SizedBox(height: 28),
              PrimaryButton(label: context.tr('Mulai sekarang', 'Get started'), onPressed: () => context.push('/daftar')),
              const SizedBox(height: 12),
              SecondaryButton(label: context.tr('Saya sudah punya akun', 'I already have an account'), onPressed: () => context.push('/masuk')),
            ],
          ),
        ),
      ),
    );
  }
}

TextStyle _mono(BuildContext context) => GoogleFonts.robotoMono(fontSize: 16, height: 30 / 16, color: context.colors.ink);

class _Example extends StatelessWidget {
  const _Example();

  Widget _caps(BuildContext context, String t, EdgeInsets p) =>
      Padding(padding: p, child: Text(t, style: appText(12, weight: FontWeight.w700, color: context.colors.muted, letterSpacing: 0.4)));

  Widget _line(BuildContext context, int n, String text, {bool cursor = false}) => Row(children: [
        SizedBox(
            width: 22,
            child: Text('$n', textAlign: TextAlign.right, style: appText(13, color: context.colors.faint))),
        const SizedBox(width: 14),
        Text(text, style: _mono(context)),
        if (cursor) Container(width: 2, height: 20, margin: const EdgeInsets.only(left: 1), color: context.colors.ink),
      ]);

  Widget _row(BuildContext context, String name, String sub, String total) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 9),
        decoration: BoxDecoration(border: Border(top: BorderSide(color: context.colors.border))),
        child: Row(children: [
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(name, style: appText(15, weight: FontWeight.w700)),
              Text(sub, style: appText(13, color: context.colors.muted)),
            ]),
          ),
          Text(total, style: appText(15, weight: FontWeight.w700)),
        ]),
      );

  @override
  Widget build(BuildContext context) {
    return Semantics(
      label: context.tr('Contoh: teks jualan diubah menjadi transaksi', 'Example: sales text turned into a transaction'),
      child: ExcludeSemantics(
        child: Column(children: [
          Container(
            width: double.infinity,
            padding: const EdgeInsets.fromLTRB(6, 10, 14, 10),
            decoration: BoxDecoration(
              color: context.colors.surface,
              border: Border.all(color: context.colors.ink, width: 2),
              borderRadius: BorderRadius.circular(24),
            ),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              _caps(context, context.tr('KAMU TULIS', 'YOU WRITE'), const EdgeInsets.fromLTRB(14, 2, 0, 2)),
              Padding(padding: const EdgeInsets.only(left: 0), child: _line(context, 1, context.tr('nasi goreng 2', 'fried rice 2'))),
              _line(context, 2, context.tr('es teh manis 3', 'sweet iced tea 3'), cursor: true),
            ]),
          ),
          const SizedBox(height: 16),
          Container(
            decoration: BoxDecoration(
              color: context.colors.surface,
              border: Border.all(color: context.colors.border),
              borderRadius: BorderRadius.circular(24),
            ),
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              _caps(context, context.tr('APLIKASI CATAT', 'LOG APP'), const EdgeInsets.fromLTRB(16, 10, 16, 6)),
              _row(context, context.tr('Nasi goreng', 'Fried rice'), context.tr('2 × Rp15.000 · stok 20 → 18', '2 × Rp15.000 · stock 20 → 18'), 'Rp30.000'),
              _row(context, context.tr('Es teh manis', 'Sweet iced tea'), context.tr('3 × Rp5.000 · stok 40 → 37', '3 × Rp5.000 · stock 40 → 37'), 'Rp15.000'),
              Container(
                padding: const EdgeInsets.fromLTRB(16, 10, 16, 8),
                decoration: BoxDecoration(border: Border(top: BorderSide(color: context.colors.border))),
                child: Row(children: [
                  Expanded(child: Text('Total', style: appText(14, weight: FontWeight.w700, color: context.colors.label))),
                  Text('Rp45.000', style: appText(20, weight: FontWeight.w800, letterSpacing: -0.3)),
                ]),
              ),
            ]),
          ),
        ]),
      ),
    );
  }
}
