import 'package:flutter/foundation.dart';

import '../../data/api_exception.dart';
import '../../data/repositories/auth_repository.dart';
import '../../data/session.dart';
import '../../data/api_error_text.dart';
import '../core/l10n.dart';

class RegisterViewModel extends ChangeNotifier {
  RegisterViewModel(this._auth, this._session);

  final AuthRepository _auth;
  final Session _session;

  bool running = false;

  /// Error text by field: `display_name`, `email`, `password`, or `form`.
  final Map<String, String> errors = {};

  void edited(String field) {
    if (errors.remove(field) != null || errors.remove('form') != null) notifyListeners();
  }

  /// The same checks as the API, so an obvious mistake never costs a request.
  static Map<String, String> validate(String name, String email, String password, {bool en = false}) => {
        if (name.trim().isEmpty) 'display_name': en ? 'Name cannot be empty.' : 'Nama tidak boleh kosong.',
        if (email.trim().isEmpty) 'email': en ? 'Email cannot be empty.' : 'Email tidak boleh kosong.',
        if (password.length < 8 || password.length > 128) 'password': en ? 'Password must be 8 to 128 characters.' : 'Password harus 8 sampai 128 karakter.',
      };

  Future<void> register(String name, String email, String password) async {
    if (running) return;
    errors
      ..clear()
      ..addAll(validate(name, email, password, en: appEnglish));
    if (errors.isNotEmpty) return notifyListeners();
    running = true;
    notifyListeners();
    try {
      final r = await _auth.register(name.trim(), email.trim(), password);
      await _session.signIn(r.token, r.user);
    } on ApiException catch (e) {
      final field = e.code == 'email_taken' ? 'email' : e.details?['field'];
      errors[field is String && const {'display_name', 'email', 'password'}.contains(field) ? field : 'form'] =
          errorText(e, en: appEnglish);
    } on NetworkException catch (e) {
      errors['form'] = errorText(e, en: appEnglish);
    } finally {
      running = false;
      notifyListeners();
    }
  }
}
