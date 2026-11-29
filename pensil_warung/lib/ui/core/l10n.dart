import 'package:material_ui/material_ui.dart';

/// True when the app shows English. Set by `DisplaySettings`; read by code with no
/// `BuildContext` (view models, `format.dart`). Widgets use `context.isEn` / `context.tr` instead.
bool appEnglish = false;

/// Marks every element dirty. Screens that only call `format.dart` helpers never depend on the
/// locale, so after a language switch they would keep the old text (tabs stay alive).
void rebuildAll() {
  void r(Element e) {
    e.markNeedsBuild();
    e.visitChildren(r);
  }

  final root = WidgetsBinding.instance.rootElement;
  if (root != null) r(root);
}

extension AppL10n on BuildContext {
  /// Reads [appEnglish] (not the locale itself, so a bare `MaterialApp` in a test stays Indonesian);
  /// the `localeOf` call only makes the widget rebuild when the app's locale changes.
  bool get isEn {
    Localizations.localeOf(this);
    return appEnglish;
  }

  /// `context.tr('Simpan', 'Save')`: the Indonesian text, or the English one.
  String tr(String id, String en) => isEn ? en : id;
}
