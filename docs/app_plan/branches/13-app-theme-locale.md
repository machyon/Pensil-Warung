# 13 · `feature/app-theme-locale` (foundation for dark mode + English)

**Goal:** the plumbing that lets every screen be dark or light, and Indonesian or English. After this branch the whole app already switches colours (with the token map below) and language for the shared widgets. The per-screen work (branches 14a–14e) runs in parallel on top of it.

Read first: `decisions.md` ("Dark mode and English", 2026-11-29), `conventions.md` (Theme and language).

Design sources (local copies, absolute paths, not committed):
- Dark: `/home/machyons/Documents/Vocational/Project/Pensil-Warung/.design/dark/project/Gelap_<Name>.dc.html` (canvas https://claude.ai/artifact/H4TRzDsf6y5dKrcCKXmzrc)
- English (dark screens with English copy): `/home/machyons/Documents/Vocational/Project/Pensil-Warung/.design/english/project/Gelap_<Name>.dc.html` (canvas https://claude.ai/artifact/NvHfgzspGLCZmVHmgrKait)

## Work
1. **Colour tokens become theme-aware.** In `ui/core/theme.dart`, turn `AppColors` into a `ThemeExtension<AppColors>` with the same field names, plus `AppColors.light` and `AppColors.dark`. Add `extension on BuildContext { AppColors get colors => Theme.of(this).extension<AppColors>()!; }`. `buildTheme(Brightness)` builds both `ThemeData`s.
2. **Replace every `AppColors.x` in `lib/` with `context.colors.x`** (about 474 uses). Where there is no `context` (helper functions, field initialisers), pass `AppColors c` in. Drop `const` where it now fails. `appText()`'s default `color` becomes `null`, so text inherits the theme's colour. Change nothing else on those screens: the per-screen fixes belong to 14a–14e.
3. **Extra tokens** that the dark design needs and the light code hard-codes. Add them to `AppColors` with their light value (what the code uses today) and their dark value: `danger` (`#B3261E` light, `#FF453A` dark, used by delete/Keluar), `track` (segmented track: light value from `segmented_tabs.dart`, dark `#31302F`), `shadow`. Leave other one-off colours (crop screen `#111110`, Barang share-bar segment colours, landing glow) to the area branches.
4. **Tema works.** `DisplaySettings.tema` 0/1/2 → `ThemeMode.light/dark/system` on `MaterialApp.router` (`theme`, `darkTheme`, `themeMode`). The system status bar and navigation bar icons follow the active brightness (`AnnotatedRegion<SystemUiOverlayStyle>` or `ThemeData.appBarTheme.systemOverlayStyle`). Splash: `lib/splash_screen.dart` uses the tokens. Android `values-night/styles.xml` + a `drawable-night/launch_background.xml` with `#11100F`, so a dark phone doesn't flash light.
5. **Language.**
   - Add `flutter_localizations` (SDK). `MaterialApp.router` gets `supportedLocales: [Locale('id'), Locale('en')]`, the three global delegates, and `locale` from `DisplaySettings`.
   - `Prefs.language` (0 Indonesia, 1 English, 2 Ikuti HP; default 0) and `DisplaySettings.language`, like `tema`. Ikuti HP = English when the phone's first locale is `en`, otherwise Indonesian.
   - `lib/ui/core/l10n.dart`: `extension on BuildContext { bool get isEn => Localizations.localeOf(this).languageCode == 'en'; String tr(String id, String en) => isEn ? en : id; }`. For code without a context (view models), pass `bool en` in.
   - `format.dart`: day and month names follow the language (`Intl.defaultLocale`, set when the language changes, with `initializeDateFormatting` for `id` and `en`). Money keeps the `id_ID` grouping in both languages (`Rp30.000`, as the English design shows). Compact money stays `887rb` / `1,2jt` in Indonesian; English uses `887k` / `1.2M`. Test both.
6. **Tampilan rows.** In Pengaturan [10] (and the broadcaster's Akun, which reuses it), add a "Bahasa" row under Tema with Indonesia / English / Ikuti HP, in the same segmented style. In English the labels read Language, and Indonesia / English / Match phone. Tema in English reads Theme, and Light / Dark / Match phone. Ukuran tulisan in English reads Text size, and Small / Medium / Large (from `Gelap_Pengaturan` in the English canvas). Translate only these rows here: the rest of Pengaturan is 14e.
7. **API errors in English.** `lib/data/api_error_text.dart`: `String errorText(ApiException e, {required bool en})` returns the server's `message` in Indonesian. In English it returns an English text per known `code` (every code in `docs/api.md`), or the server message for an unknown code. `NetworkException`'s text gets both languages too. Replace the places that show `exception.message` with it (grep `\.message`).
8. **Shared widgets in `ui/core/widgets/`**: dark per the design and English per the English canvas. `MainNav` labels Produk / Catat / Histori → Products / Log / History, Siaran / Tulis / Akun → Broadcasts / Write / Account (check the English Siaran screens). `AppHeader`, `BackHeader`, `ErrorView`, `EmptyState`, `AppSheet` (button labels passed in stay the caller's job), `SegmentedTabs`, `MonthStepper` ("Bulan November 2026" → check `Gelap_HistKartuPanah` in English), `DayCard`, `LabeledField` (show-password tooltip), `ProductAvatar`, `buttons.dart`.

## Dark token map (light → dark)
Starting point, read off the dark canvas. Confirm each one by comparing a light screen in `/home/machyons/Documents/Vocational/Project/Pensil-Warung/.design/project/` with its `Gelap_` twin. Note any token that doesn't map one-to-one in the PR.

| Token | Light | Dark |
|---|---|---|
| ink | `#1B1B19` | `#EAE9E7` |
| paper | `#F3F2F1` | `#11100F` |
| surface | `#FFFFFF` | `#1C1C1A` |
| border | `#E3E3E1` | `#2E2E2C` |
| fieldBorder | `#D1D1D0` | `#484846` |
| muted | `#626260` | `#ADACA9` |
| label | `#4F4F4D` | `#CDCCCA` |
| faint | `#8C8B89` | `#757472` |
| chip | `#EAE9E8` | `#262524` |
| disabled / onDisabled | `#DEDEDD` / `#7C7B79` | `#31302F` / `#696966` |
| avatar | `#3A3A38` | `#4D4D4B` (letter `#EAE9E7`) |
| accent / onAccent | `#FFC727` / `#2A2000` | `#EEC14E` / `#2A2000` |
| error / errorBg | `#B63325` / `#F6E7E5` | `#FF453A` / `#422E29` |

Careful: `surface` is used both as a card fill and as "white text on a dark fill" (for example the danger button's text). Those text uses must not turn `#1C1C1A` in dark. Give them their own token (`onDanger`, `onAvatar`) or `Colors.white`, as the design shows.

## Commits
1. `feat(app-theme): AppColors as a ThemeExtension with light and dark`
2. `refactor(app-theme): read colours from context.colors everywhere`
3. `feat(app-theme): Tema switches light, dark and follow phone`
4. `feat(app-l10n): language pref, Bahasa row, tr() and localized dates`
5. `feat(app-l10n): English API error texts by code`
6. `feat(app-l10n): shared widgets in dark and English`
7. `test(app-l10n): tema and language prefs, error text fallback, English dates and compact money`

## Done when
- `flutter analyze` is clean and `flutter test` passes. Existing tests stay Indonesian and light, untouched.
- On the emulator, switching Tema to Gelap turns every screen's background, cards, text and nav dark without a restart, and Ikuti HP follows the phone. Some screens may still have light one-off colours, which 14a–14e fix.
- Bahasa English turns the nav, headers, Tampilan rows, error views and dates English, without a restart.
- No `AppColors.<token>` static reads remain (`grep -rn "AppColors\.\(ink\|paper\|surface\)" lib` is empty).
