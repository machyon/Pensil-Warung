import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../data/repositories/account_repository.dart';
import '../../data/session.dart';
import '../core/l10n.dart';
import '../core/theme.dart';
import '../core/widgets/buttons.dart';
import '../core/widgets/labeled_field.dart';
import 'account_view_model.dart';
import 'settings_widgets.dart';

/// [10a] Ubah username.
class UsernameScreen extends StatelessWidget {
  const UsernameScreen({super.key});

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => UsernameViewModel(c.read<AccountRepository>(), c.read<Session>()),
        child: const _Body(),
      );
}

class _Body extends StatefulWidget {
  const _Body();

  @override
  State<_Body> createState() => _BodyState();
}

class _BodyState extends State<_Body> {
  final _name = TextEditingController();

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<UsernameViewModel>();
    final current = context.select<Session, String>((s) => s.user?.username ?? '');
    final value = _name.text.trim();
    final ok = UsernameViewModel.valid.hasMatch(value) && value != current;
    return SettingsPage(
      title: context.tr('Ubah username', 'Change username'),
      bottom: PrimaryButton(
        label: context.tr('Simpan', 'Save'),
        busy: vm.running,
        onPressed: ok
            ? () async {
                if (await vm.save(value) && context.mounted) Navigator.pop(context);
              }
            : null,
      ),
      children: [
        FormCard(children: [
          Row(children: [
            Container(
              width: 40,
              height: 40,
              alignment: Alignment.center,
              decoration: BoxDecoration(color: context.colors.avatar, shape: BoxShape.circle),
              child: Text(current.isEmpty ? '?' : current[0].toUpperCase(),
                  style: appText(16, weight: FontWeight.w800, color: context.colors.onAvatar)),
            ),
            const SizedBox(width: 12),
            Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(context.tr('Sekarang', 'Current'), style: appText(13, weight: FontWeight.w600, color: context.colors.muted)),
              Text(current, style: appText(16, weight: FontWeight.w700)),
            ]),
          ]),
          Divider(height: 1, color: context.colors.border),
          LabeledField(
            label: context.tr('Username baru', 'New username'),
            controller: _name,
            autofocus: true,
            error: vm.usernameError ?? vm.error,
            onChanged: (_) {
              vm.edited();
              setState(() {});
            },
          ),
        ]),
        InfoNote(context.tr('3 sampai 30 karakter. Huruf kecil, angka, dan garis bawah. Tanpa spasi.',
            '3 to 30 characters. Lowercase letters, numbers, and underscores. No spaces.')),
      ],
    );
  }
}
