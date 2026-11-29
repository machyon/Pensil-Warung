import 'package:material_ui/material_ui.dart';

import '../../data/prefs.dart';

/// Tampilan: text size, tema and language, applied to the whole app.
class DisplaySettings extends ChangeNotifier {
  DisplaySettings(this._prefs) : textSize = _prefs.textSize, tema = _prefs.tema;

  final Prefs _prefs;

  static const textSizeLabels = ['Kecil', 'Sedang', 'Besar'];
  static const temaLabels = ['Terang', 'Gelap', 'Ikuti HP'];
  static const _scales = [0.9, 1.0, 1.2];

  int textSize;
  int tema;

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
}
