import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../data/repositories/account_repository.dart';
import '../../data/session.dart';
import '../core/theme.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';
import '../core/widgets/segmented_tabs.dart';
import '../catat/catat_view_model.dart';
import 'google_reauth.dart';
import '../core/l10n.dart';
import 'display_settings.dart';
import 'settings_widgets.dart';

/// [10] Pengaturan. Opened from the avatar of any header.
class SettingsScreen extends StatefulWidget {
  const SettingsScreen({super.key, this.tab = false});

  /// The broadcaster's Akun tab: same rows, no back arrow.
  final bool tab;

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      final session = context.read<Session>();
      try {
        session.setUser(await context.read<AccountRepository>().me());
      } catch (_) {} // the cached user stays; a 401 is handled by ApiClient
    });
  }

  @override
  Widget build(BuildContext context) {
    final user = context.watch<Session>().user;
    if (user == null) return const SizedBox.shrink();
    final display = context.watch<DisplaySettings>();
    return SettingsPage(
      title: widget.tab ? context.tr('Akun', 'Account') : context.tr('Pengaturan', 'Settings'),
      titleSize: 30,
      tab: widget.tab,
      children: [
        Container(
          padding: const EdgeInsets.fromLTRB(24, 32, 24, 28),
          decoration: BoxDecoration(
            color: context.colors.surface,
            border: Border.all(color: context.colors.border),
            borderRadius: BorderRadius.circular(28),
          ),
          child: Column(children: [
            Container(
              width: 112,
              height: 112,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: context.colors.avatar,
                shape: BoxShape.circle,
                boxShadow: [BoxShadow(color: context.colors.paper, spreadRadius: 6)],
              ),
              child: Text(user.username[0].toUpperCase(), style: appText(48, weight: FontWeight.w800, color: context.colors.onAvatar)),
            ),
            const SizedBox(height: 16),
            Text(user.username, textAlign: TextAlign.center, style: appText(26, weight: FontWeight.w800, letterSpacing: -0.4)),
            const SizedBox(height: 4),
            Text(user.email, textAlign: TextAlign.center, style: appText(16, color: context.colors.muted)),
            if (user.isBroadcaster) ...[
              const SizedBox(height: 14),
              Container(
                padding: const EdgeInsets.fromLTRB(10, 5, 12, 5),
                decoration: BoxDecoration(color: context.colors.chip, borderRadius: BorderRadius.circular(14)),
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  const Icon(Icons.campaign_outlined, size: 16),
                  const SizedBox(width: 6),
                  Text(context.tr('Penyiar', 'Broadcaster'), style: appText(13, weight: FontWeight.w800)),
                ]),
              ),
            ],
          ]),
        ),
        SettingsSection(title: context.tr('Akun', 'Account'), children: [
          SettingsRow(
              icon: Icons.person_outline_rounded,
              label: context.tr('Username', 'Username'),
              value: user.username,
              onTap: () => context.push('/pengaturan/username')),
          SettingsRow(
              icon: Icons.mail_outline_rounded,
              label: 'Email',
              value: user.email,
              onTap: user.hasPassword ? () => context.push('/pengaturan/email') : null),
          if (user.hasPassword)
            SettingsRow(
                icon: Icons.lock_outline_rounded,
                label: context.tr('Kata sandi', 'Password'),
                value: '••••••••',
                onTap: () => context.push('/pengaturan/sandi')),
        ]),
        SettingsSection(title: context.tr('Tampilan', 'Appearance'), children: [
          _Choice(
              icon: Icons.contrast_rounded,
              label: context.tr('Tema', 'Theme'),
              labels: context.isEn ? const ['Light', 'Dark', 'Match phone'] : DisplaySettings.temaLabels,
              selected: display.tema,
              onChanged: display.setTema),
          _Choice(
              icon: Icons.translate_rounded,
              label: context.tr('Bahasa', 'Language'),
              labels: context.isEn ? DisplaySettings.languageLabelsEn : DisplaySettings.languageLabels,
              selected: display.language,
              onChanged: display.setLanguage),
          _Choice(
              icon: Icons.text_fields_rounded,
              label: context.tr('Ukuran tulisan', 'Text size'),
              labels: context.isEn ? const ['Small', 'Medium', 'Large'] : DisplaySettings.textSizeLabels,
              selected: display.textSize,
              onChanged: display.setTextSize),
        ]),
        SettingsSection(title: context.tr('Bantuan', 'Help'), children: [
          SettingsRow(icon: Icons.info_outline_rounded, label: context.tr('Tentang Pensil Warung', 'About Pensil Warung'), onTap: () => context.push('/pengaturan/tentang')),
        ]),
        SettingsSection(title: 'Legal', children: [
          SettingsRow(icon: Icons.description_outlined, label: context.tr('Syarat & Ketentuan', 'Terms & Conditions'), onTap: () => context.push('/pengaturan/syarat')),
          SettingsRow(icon: Icons.verified_user_outlined, label: context.tr('Kebijakan Privasi', 'Privacy Policy'), onTap: () => context.push('/pengaturan/privasi')),
        ]),
        _Tile(
          height: 56,
          label: context.tr('Keluar', 'Log out'),
          icon: Icons.logout_rounded,
          border: true,
          onTap: () => _confirmSignOut(context),
        ),
        if (!user.isBroadcaster)
          _Tile(height: 48, label: context.tr('Hapus akun', 'Delete account'), icon: Icons.delete_outline_rounded, onTap: () => context.push('/pengaturan/hapus')),
      ],
    );
  }
}

Future<void> _confirmSignOut(BuildContext context) async {
  final unsaved = context.read<CatatViewModel>().unsavedLines;
  final session = context.read<Session>();
  final google = context.read<GoogleReauth>();
  final ok = await showAppSheet<bool>(
    context,
    builder: (context) => Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Container(
            width: 48,
            height: 48,
            decoration: BoxDecoration(color: context.colors.errorBg, shape: BoxShape.circle),
            child: Icon(Icons.logout_rounded, color: context.colors.danger),
          ),
          const SizedBox(width: 14),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(context.tr('Keluar dari akun?', 'Log out of your account?'), style: appText(22, weight: FontWeight.w800, letterSpacing: -0.4).copyWith(height: 28 / 22)),
              const SizedBox(height: 4),
              Text(context.tr('Jualan yang sudah disimpan tetap aman. Catatan yang belum disimpan di HP ini akan hilang.',
                  'Sales you have saved are safe. Notes not yet saved on this phone will be lost.'),
                  style: appText(14, color: context.colors.label).copyWith(height: 20 / 14)),
            ]),
          ),
        ]),
        if (unsaved > 0) ...[
          const SizedBox(height: 16),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
            decoration: BoxDecoration(color: context.colors.paper, borderRadius: BorderRadius.circular(16)),
            child: Row(children: [
              const Icon(Icons.edit_note_rounded, size: 20),
              const SizedBox(width: 10),
              Expanded(child: Text(context.tr('$unsaved baris di Catat belum disimpan', unsaved == 1 ? '1 line in Log not saved yet' : '$unsaved lines in Log not saved yet'), style: appText(13, weight: FontWeight.w600))),
            ]),
          ),
        ],
        const SizedBox(height: 16),
        Row(children: [
          Expanded(child: SecondaryButton(label: context.tr('Batal', 'Cancel'), onPressed: () => Navigator.pop(context, false))),
          const SizedBox(width: 12),
          Expanded(child: DangerButton(label: context.tr('Keluar', 'Log out'), onPressed: () => Navigator.pop(context, true))),
        ]),
      ],
    ),
  );
  if (ok != true) return;
  await google.signOut();
  await session.signOut(); // the router leaves for Landing
}

class _Tile extends StatelessWidget {
  const _Tile({required this.height, required this.label, required this.icon, required this.onTap, this.border = false});

  final double height;
  final String label;
  final IconData icon;
  final bool border;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Material(
        color: border ? context.colors.surface : Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(18),
          side: border ? BorderSide(color: context.colors.border) : BorderSide.none,
        ),
        child: InkWell(
          borderRadius: BorderRadius.circular(18),
          onTap: onTap,
          child: SizedBox(
            height: height,
            child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
              Icon(icon, size: border ? 20 : 18, color: context.colors.danger),
              SizedBox(width: border ? 10 : 8),
              Text(label, style: appText(border ? 17 : 15, weight: FontWeight.w700, color: context.colors.danger)),
            ]),
          ),
        ),
      );
}

class _Choice extends StatelessWidget {
  const _Choice({required this.icon, required this.label, required this.labels, required this.selected, required this.onChanged});

  final IconData icon;
  final String label;
  final List<String> labels;
  final int selected;
  final ValueChanged<int> onChanged;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.all(16),
        child: Column(children: [
          Row(children: [
            RowIcon(icon),
            const SizedBox(width: 14),
            Expanded(child: Text(label, style: appText(16, weight: FontWeight.w700))),
          ]),
          const SizedBox(height: 12),
          SegmentedTabs(labels: labels, selected: selected, onChanged: onChanged, yellow: true),
        ]),
      );
}
