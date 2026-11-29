import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pensil_warung/data/api_error_text.dart';
import 'package:pensil_warung/data/api_exception.dart';
import 'package:pensil_warung/data/prefs.dart';
import 'package:pensil_warung/ui/core/format.dart';
import 'package:pensil_warung/ui/core/l10n.dart';
import 'package:pensil_warung/ui/core/theme.dart';
import 'package:pensil_warung/ui/core/widgets/main_nav.dart';
import 'package:pensil_warung/ui/settings/display_settings.dart';
import 'package:shared_preferences/shared_preferences.dart';

ApiException _api(String code, String message) => ApiException(status: 422, code: code, message: message);

void main() {
  tearDown(() => appEnglish = false);

  Future<DisplaySettings> display(Map<String, Object> saved, {String phone = 'en'}) async {
    SharedPreferences.setMockInitialValues(saved);
    final p = Prefs(await SharedPreferences.getInstance());
    return DisplaySettings(p, phoneLocale: () => Locale(phone));
  }

  test('tema and language are saved; Ikuti HP follows the phone', () async {
    final d = await display({});
    expect((d.themeMode, d.language, d.locale.languageCode, appEnglish), (ThemeMode.light, 0, 'id', false));
    d.setTema(1);
    expect(d.themeMode, ThemeMode.dark);
    d.setTema(2);
    expect(d.themeMode, ThemeMode.system);
    d.setLanguage(1);
    expect((d.locale.languageCode, appEnglish), ('en', true));
    d.setLanguage(2); // phone is English
    expect(d.locale.languageCode, 'en');
    final p = await display({'language': 2}, phone: 'id');
    expect((p.locale.languageCode, appEnglish), ('id', false));
    final back = await display({'tema': 1, 'language': 1});
    expect((back.themeMode, back.locale.languageCode), (ThemeMode.dark, 'en'));
  });

  test('errorText: Indonesian is the server message, English is per code, unknown code falls back', () {
    final e = _api('stock_insufficient', 'Stok tidak cukup.');
    expect(errorText(e, en: false), 'Stok tidak cukup.');
    expect(errorText(e, en: true), 'Not enough stock.');
    expect(errorText(_api('brand_new_code', 'Pesan baru.'), en: true), 'Pesan baru.');
    expect(errorText(_api('invalid_credentials', 'Kata sandi saat ini salah.'), en: true), 'Current password is wrong.');
    expect(errorText(const NetworkException(), en: false), 'Tidak ada koneksi. Coba lagi.');
    expect(errorText(const NetworkException(), en: true), 'No connection. Try again.');
  });

  test('English dates and compact money; rupiah grouping stays', () {
    final t = DateTime.utc(2026, 11, 26, 20, 5);
    appEnglish = true;
    expect(wibDate(t), 'Friday, 27 November 2026');
    expect(wibDateShort(t), 'Friday, 27 Nov 2026');
    expect(monthYear(2026, 11), 'November 2026');
    expect(rupiah(30000), 'Rp30.000');
    expect(rupiahCompact(887000), '887k');
    expect(rupiahCompact(1234567), '1.2M');
    expect(rupiahCompact(28700000), '28.7M');
    expect(rupiahCompact(1000000), '1M');
    expect(timeAgo(t, now: t.add(const Duration(minutes: 7))), '7 min ago');
    appEnglish = false;
    expect(rupiahCompact(1234567), '1,2jt');
    expect(wibDate(t), 'Jumat, 27 November 2026');
  });

  testWidgets('dark theme gives dark tokens; MainNav labels follow the language', (tester) async {
    late AppColors colors;
    Future<void> pump(bool en) async {
      appEnglish = en;
      await tester.pumpWidget(MaterialApp(
        theme: buildTheme(Brightness.light),
        darkTheme: buildTheme(Brightness.dark),
        themeMode: ThemeMode.dark,
        locale: Locale(en ? 'en' : 'id'),
        supportedLocales: const [Locale('id'), Locale('en')],
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        home: Builder(builder: (context) {
          colors = context.colors;
          return Scaffold(bottomNavigationBar: MainNav(items: userNavItems, selected: 0, onTap: (_) {}));
        }),
      ));
    }

    await pump(false);
    expect(colors.paper, const Color(0xFF11100F));
    expect(colors.accent, const Color(0xFFEEC14E));
    expect(find.text('Produk'), findsOneWidget);
    await pump(true);
    expect(find.text('Products'), findsOneWidget);
    expect(find.text('Log'), findsOneWidget);
  });

  testWidgets('rebuildAll refreshes a const widget that only calls a format helper', (tester) async {
    await tester.pumpWidget(const MaterialApp(home: _DayName()));
    expect(find.text('Senin'), findsOneWidget);
    appEnglish = true;
    rebuildAll();
    await tester.pump();
    expect(find.text('Monday'), findsOneWidget);
  });
}

class _DayName extends StatelessWidget {
  const _DayName();

  @override
  Widget build(BuildContext context) => Text(dayNames[0]);
}
