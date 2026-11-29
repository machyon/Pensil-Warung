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
import 'login_view_model.dart';

class LoginScreen extends StatelessWidget {
  const LoginScreen({super.key});

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => LoginViewModel(c.read<AuthRepository>(), c.read<Session>()),
        child: const _LoginBody(),
      );
}

class _LoginBody extends StatefulWidget {
  const _LoginBody();

  @override
  State<_LoginBody> createState() => _LoginBodyState();
}

class _LoginBodyState extends State<_LoginBody> {
  final _email = TextEditingController();
  final _password = TextEditingController();

  @override
  void dispose() {
    _email.dispose();
    _password.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<LoginViewModel>();
    return Scaffold(
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const AuthBackHeader(brand: true),
              const SizedBox(height: 4),
              Text(context.tr('Masuk', 'Log in'), style: appText(34, weight: FontWeight.w800, letterSpacing: -0.8)),
              const SizedBox(height: 8),
              Text(context.tr('Lanjutkan catatan jualanmu.', 'Continue your sales log.'), style: appText(16, color: context.colors.muted)),
              const SizedBox(height: 24),
              LabeledField(
                label: 'Email',
                controller: _email,
                hint: context.tr('nama@email.com', 'name@email.com'),
                keyboardType: TextInputType.emailAddress,
                textInputAction: TextInputAction.next,
                onChanged: (_) => vm.edited(),
              ),
              const SizedBox(height: 16),
              LabeledField(
                label: 'Password',
                controller: _password,
                hint: context.tr('Password kamu', 'Your password'),
                password: true,
                error: vm.wrongPassword ? context.tr('Email atau kata sandi salah', 'Wrong email or password') : null,
                onChanged: (_) => vm.edited(),
              ),
              if (vm.error != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(vm.error!, style: appText(14, weight: FontWeight.w700, color: context.colors.error)),
                ),
              const SizedBox(height: 24),
              PrimaryButton(
                label: context.tr('Masuk', 'Log in'),
                busy: vm.running,
                onPressed: () => vm.login(_email.text, _password.text),
              ),
              const SizedBox(height: 16),
              OrDivider(),
              const SizedBox(height: 16),
              GoogleButton(label: context.tr('Masuk dengan Google', 'Log in with Google')),
              const SizedBox(height: 24),
              SwitchLink(
                text: context.tr('Belum punya akun?', "Don't have an account?"),
                action: context.tr('Daftar', 'Sign up'),
                onTap: () => context.pushReplacement('/daftar')),
            ],
          ),
        ),
      ),
    );
  }
}
