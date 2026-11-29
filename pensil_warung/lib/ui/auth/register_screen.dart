import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../data/repositories/auth_repository.dart';
import '../../data/session.dart';
import '../core/l10n.dart';
import '../core/theme.dart';
import '../core/widgets/buttons.dart';
import '../core/widgets/labeled_field.dart';
import 'auth_widgets.dart';
import 'google_button.dart';
import 'register_view_model.dart';

class RegisterScreen extends StatelessWidget {
  const RegisterScreen({super.key});

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => RegisterViewModel(c.read<AuthRepository>(), c.read<Session>()),
        child: const _RegisterBody(),
      );
}

class _RegisterBody extends StatefulWidget {
  const _RegisterBody();

  @override
  State<_RegisterBody> createState() => _RegisterBodyState();
}

class _RegisterBodyState extends State<_RegisterBody> {
  final _name = TextEditingController();
  final _email = TextEditingController();
  final _password = TextEditingController();

  @override
  void dispose() {
    _name.dispose();
    _email.dispose();
    _password.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<RegisterViewModel>();
    return Scaffold(
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const AuthBackHeader(),
              const SizedBox(height: 4),
              Text(context.tr('Buat akun', 'Create account'), style: appText(34, weight: FontWeight.w800, letterSpacing: -0.8)),
              const SizedBox(height: 8),
              Text(context.tr('Gratis dan tanpa iklan.', 'Free and ad-free.'), style: appText(16, color: context.colors.muted)),
              const SizedBox(height: 24),
              LabeledField(
                label: context.tr('Nama', 'Name'),
                controller: _name,
                hint: context.tr('Nama kamu', 'Your name'),
                error: vm.errors['display_name'],
                textInputAction: TextInputAction.next,
                onChanged: (_) => vm.edited('display_name'),
              ),
              const SizedBox(height: 16),
              LabeledField(
                label: 'Email',
                controller: _email,
                hint: context.tr('nama@email.com', 'name@email.com'),
                keyboardType: TextInputType.emailAddress,
                error: vm.errors['email'],
                textInputAction: TextInputAction.next,
                onChanged: (_) => vm.edited('email'),
              ),
              const SizedBox(height: 16),
              LabeledField(
                label: 'Password',
                controller: _password,
                hint: context.tr('Minimal 8 karakter', 'At least 8 characters'),
                password: true,
                helper: context.tr('Minimal 8 karakter.', 'At least 8 characters.'),
                error: vm.errors['password'],
                onChanged: (_) => vm.edited('password'),
              ),
              if (vm.errors['form'] != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(vm.errors['form']!, style: appText(14, weight: FontWeight.w700, color: context.colors.error)),
                ),
              const SizedBox(height: 24),
              PrimaryButton(
                label: context.tr('Daftar', 'Sign up'),
                busy: vm.running,
                onPressed: () => vm.register(_name.text, _email.text, _password.text),
              ),
              const SizedBox(height: 16),
              OrDivider(),
              const SizedBox(height: 16),
              GoogleButton(label: context.tr('Daftar dengan Google', 'Sign up with Google')),
              const SizedBox(height: 24),
              SwitchLink(
                text: context.tr('Sudah punya akun?', 'Already have an account?'),
                action: context.tr('Masuk', 'Log in'),
                onTap: () => context.pushReplacement('/masuk')),
            ],
          ),
        ),
      ),
    );
  }
}
