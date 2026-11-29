import 'package:material_ui/material_ui.dart';

import '../../data/prefs.dart';
import '../core/l10n.dart';

/// Tampilan: text size, tema and language, applied to the whole app.
class DisplaySettings extends ChangeNotifier {
  DisplaySettings(this._prefs, {Locale Function()? phoneLocale})
      : _phoneLocale = phoneLocale ?? (() => WidgetsBinding.instance.platformDispatcher.locale),
        textSize = _prefs.textSize,
        tema = _prefs.tema,
        language = _prefs.language {
    appEnglish = locale.languageCode == 'en';
  }

  final Prefs _prefs;
  final Locale Function() _phoneLocale;

  static const textSizeLabels = ['Kecil', 'Sedang', 'Besar'];
  static const temaLabels = ['Terang', 'Gelap', 'Ikuti HP'];
  static const languageLabels = ['Indonesia', 'English', 'Ikuti HP'];
  static const languageLabelsEn = ['Indonesia', 'English', 'Match phone'];
  static const _scales = [0.9, 1.0, 1.2];

  int textSize;
  int tema;

  /// 0 Indonesia, 1 English, 2 Ikuti HP.
  int language;

  /// Ikuti HP is English only when the phone's first locale is `en`.
  Locale get locale => switch (language) {
        1 => const Locale('en'),
        2 => _phoneLocale().languageCode == 'en' ? const Locale('en') : const Locale('id'),
        _ => const Locale('id'),
      };

  ThemeMode get themeMode => const [ThemeMode.light, ThemeMode.dark, ThemeMode.system][tema];

  TextScaler get textScaler => TextScaler.linear(_scales[textSize]);

  void setTextSize(int v) {
    textSize = v;
    _prefs.setTextSize(v);
    notifyListeners();
  }

  void setTema(int v) {
    tema = v;
    _prefs.setTema(v);
    notifyListeners();
  }

  void setLanguage(int v) {
    language = v;
    _prefs.setLanguage(v);
    refresh();
  }

  /// Re-reads the language (the phone's locale may have changed).
  void refresh() {
    appEnglish = locale.languageCode == 'en';
    notifyListeners();
  }
}
