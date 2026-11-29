import 'dart:developer' as dev;

import 'package:flutter/foundation.dart';
import 'package:google_sign_in/google_sign_in.dart';

import '../../config.dart';
import '../../data/api_exception.dart';
import '../../data/repositories/auth_repository.dart';
import '../../data/session.dart';
import '../../data/api_error_text.dart';
import '../core/l10n.dart';

class GoogleSignInModel extends ChangeNotifier {
  GoogleSignInModel(this._auth, this._session);

  final AuthRepository _auth;
  final Session _session;

  bool running = false;
  static String get _failed =>
      appEnglish ? 'Google sign-in failed. Try again.' : 'Gagal masuk dengan Google. Coba lagi.';
  String? error;
  static Future<void>? _init;

  static Future<void> ensureInitialized() =>
      _init ??= GoogleSignIn.instance.initialize(serverClientId: googleServerClientId);

  Future<void> signInWithGoogle() async {
    if (running) return;
    running = true;
    error = null;
    notifyListeners();
    try {
      await ensureInitialized();
      final account = await GoogleSignIn.instance.authenticate();
      final idToken = account.authentication.idToken;
      if (idToken == null) throw StateError('no id_token');
      final r = await _auth.google(idToken);
      await _session.signIn(r.token, r.user); // the router leaves Landing
    } on GoogleSignInException catch (e) {
      if (e.code != GoogleSignInExceptionCode.canceled &&
          e.code != GoogleSignInExceptionCode.interrupted) {
        dev.log('google sign-in failed: ${e.code.name}', name: 'auth');
        error = _failed;
      }
    } on ApiException catch (e) {
      error = e.code == 'email_registered' ? errorText(e, en: appEnglish) : _failed;
    } on NetworkException catch (e) {
      error = errorText(e, en: appEnglish);
    } catch (e) {
      dev.log('google sign-in failed: ${e.runtimeType}', name: 'auth');
      error = _failed;
    } finally {
      running = false;
      notifyListeners();
    }
  }
}
