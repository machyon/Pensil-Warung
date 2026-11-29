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

/// [10d] Ubah kata sandi. The new token keeps this phone signed in.
class PasswordScreen extends StatelessWidget {
  const PasswordScreen({super.key});

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => PasswordViewModel(c.read<AccountRepository>(), c.read<Session>()),
        child: const _Body(),
      );
}

class _Body extends StatefulWidget {
  const _Body();

  @override
  State<_Body> createState() => _BodyState();
}

class _BodyState extends State<_Body> {
  final _current = TextEditingController();
  final _new = TextEditingController();
  final _repeat = TextEditingController();

  @override
  void dispose() {
    _current.dispose();
    _new.dispose();
    _repeat.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<PasswordViewModel>();
    final longEnough = _new.text.length >= 8;
    final same = _new.text.isNotEmpty && _new.text == _repeat.text;
    final ok = _current.text.isNotEmpty && longEnough && same;
    void edited(String _) {
      vm.edited();
      setState(() {});
    }

    return SettingsPage(
      title: context.tr('Ubah kata sandi', 'Change password'),
      bottom: PrimaryButton(
        label: context.tr('Simpan kata sandi', 'Save password'),
        busy: vm.running,
        onPressed: ok
            ? () async {
                if (await vm.save(_current.text, _new.text) && context.mounted) Navigator.pop(context);
              }
            : null,
      ),
      children: [
        FormCard(children: [
          LabeledField(
              label: context.tr('Kata sandi sekarang', 'Current password'), controller: _current, password: true, error: vm.currentError, onChanged: edited),
          Divider(height: 1, color: context.colors.border),
          LabeledField(label: context.tr('Kata sandi baru', 'New password'), controller: _new, password: true, error: vm.newError ?? vm.error, onChanged: edited),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
            decoration: BoxDecoration(color: context.colors.paper, borderRadius: BorderRadius.circular(16)),
            child: Column(children: [
              _Check(context.tr('Minimal 8 karakter', 'At least 8 characters'), longEnough),
              const SizedBox(height: 8),
              _Check(context.tr('Sama dengan kata sandi baru', 'Matches the new password'), same),
            ]),
          ),
          LabeledField(label: context.tr('Ulangi kata sandi baru', 'Repeat new password'), controller: _repeat, password: true, onChanged: edited),
        ]),
        InfoNote(context.tr('Setelah diganti, HP lain yang masuk dengan akun ini akan keluar otomatis.',
            'After the change, other phones signed in to this account will be logged out automatically.')),
      ],
    );
  }
}

class _Check extends StatelessWidget {
  const _Check(this.text, this.done);

  final String text;
  final bool done;

  @override
  Widget build(BuildContext context) => Row(children: [
        Container(
          width: 22,
          height: 22,
          decoration: BoxDecoration(shape: BoxShape.circle, color: done ? context.colors.ink : context.colors.disabled),
          child: Icon(Icons.check_rounded, size: 14, color: done ? context.colors.surface : context.colors.onDisabled),
        ),
        const SizedBox(width: 10),
        Expanded(child: Text(text, style: appText(14, weight: FontWeight.w600))),
      ]);
}
