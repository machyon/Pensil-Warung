# 14a–14e · Dark mode + English per area (parallel)

Five branches that run **at the same time**, each in its own git worktree, all from `develop` after branch 13 has merged. Each one makes its own area's screens match the dark design and adds English. Read "Common rules", then **only your area's section**.

## Common rules
- Read `decisions.md` ("Dark mode and English") and `conventions.md` ("Theme and language") first. Branch 13 already gave you `context.colors`, `context.tr(id, en)`, `context.isEn`, `errorText(e, en:)`, localized `format.dart` and the shared widgets in both themes and languages.
- Design files (absolute paths, outside your worktree):
  - Dark: `/home/machyons/Documents/Vocational/Project/Pensil-Warung/.design/dark/project/Gelap_<Name>.dc.html`
  - English: `/home/machyons/Documents/Vocational/Project/Pensil-Warung/.design/english/project/Gelap_<Name>.dc.html` (the same screen as the dark one, with English copy)
  - Light (the current look): the Hi-Fi canvas in `README.md`, partly copied in `/home/machyons/Documents/Vocational/Project/Pensil-Warung/.design/project/`.
- **Dark:** every colour comes from `context.colors`. When a dark screen uses a colour that no token covers, add a token to `AppColors` (light value = today's colour, dark = the design's). **Adding a token is the only edit allowed in `ui/core/theme.dart`.** Append it at the end of the field list, the constructor, `copyWith`, `lerp`, `light` and `dark`, so parallel branches merge cleanly. Don't change existing tokens or shared widgets. If one looks wrong, write it in the PR notes for the orchestrator.
- **English:** wrap every user-visible string (text, hint, tooltip, `Semantics` label, snackbar, dialog) in `context.tr('<current Indonesian>', '<English from the English canvas>')`. The Indonesian side stays exactly as it is now. Where the app's text differs from the design (see `decisions.md`, rewritten hints, dropped rows), translate the app's text in the English canvas's words: Catat → Log, Produk → Products, Histori → History, Siaran → Broadcasts, Simpan → Save, transaksi → transaction, stok → stock, barang → item.
- **Catat command words stay Indonesian in both languages** (`buat produk`, `harga`, `stok`, `ubah harga`, `hapus stok … alasan …`, `hapus`). English hints and examples explain them in English but keep the command itself Indonesian, for example "Example: buat produk kerupuk harga 2000 stok 30". The English canvas's `new …` / `price …` / `discard …` are placeholders, so don't use them.
- User data (product names, broadcast text, usernames) is never translated.
- `lib/catat/` stays pure Dart. Messages built there take a `bool en` parameter.
- Server error text: use `errorText(e, en: context.isEn)` and never show `e.message` directly.
- Only touch your area's files (listed below) plus token additions. If you need a change in another area or a shared widget, stop and say so in the PR notes.
- Tests: the existing Indonesian tests must still pass unchanged. Add one widget test per area that pumps the main screen with `ThemeMode.dark` + `Locale('en')` and finds the English title and one English action.
- No emulator in this phase (five agents share one emulator). `flutter analyze && flutter test` must pass. QA does the emulator pass.
- Copy `pensil_warung/.env` from the main checkout into your worktree if you need it (never commit it). Run `flutter pub get` first.
- Commits: `feat(app-dark-<area>): dark screens per design`, `feat(app-en-<area>): English copy`, `test(app-en-<area>): dark + English render`. Don't push or merge: the orchestrator merges.

## 14a · `feature/app-dark-en-auth`
Screens: `SplashRuang`, `AppLanding`, `Login`, `LoginSalah`, `AppDaftar`, `TanpaInternet`.
Files: `lib/ui/auth/`, `lib/ui/landing/`, `lib/ui/splash/`, `lib/ui/catat/offline_screen.dart` (TanpaInternet).
Notes: the landing glow (`0x59FFC727`) gets its dark value from `Gelap_AppLanding`. The Google button follows `Gelap_Login`.

## 14b · `feature/app-dark-en-catat`
Screens: `AppCatat`, `AppCatatIsi`, `AppCatatTanpaProduk`, `CatatKonfirmasi`, `CatatTersimpan`, `CatatLinter`.
Files: `lib/ui/catat/` (except `offline_screen.dart`), `lib/catat/` (linter, fixes and summary messages get `bool en`).
Notes: wavy error underline and line-number error colour = `error` token (`#FF453A` in dark). The linter's English messages follow `Gelap_CatatLinter` and `Gelap_AppCatatIsi` ("Item not found in your product list", "Only 18 in stock, 7 short", …), but command examples stay Indonesian (Common rules). Parser tests in `test/catat/` must pass unchanged. Add English message cases.

## 14c · `feature/app-dark-en-histori`
Screens: `HistKartuPanah`, `HistoriKosong`, `PilihBulan`, `PilihTanggal`, `TransaksiDetail`, `TransaksiUbah`, `TransaksiBatal`, `AnalitikBulan`, `AnalitikKosong`, `BarangTerjual`, plus the day list (not in the design: follow `HistKartuPanah`'s rows).
Files: `lib/ui/histori/`.
Notes: `analitik_view.dart`'s `0xFFAA8417` and `barang_screen.dart`'s `_segmentColors` take their dark values from `Gelap_AnalitikBulan` / `Gelap_BarangTerjual`. Weekday names and "Senin paling ramai"-style sentences need an English form (sentence order may change, so build the whole sentence per language, not word by word).

## 14d · `feature/app-dark-en-produk`
Screens: `AppProduk`, `ProdukDetail`, `ProdukUbah`, `ProdukHapus`, `ProdukKosong`, `ProdukCariKosong`, `AppTambahBarang`, `FotoPilih`, `FotoPotong`.
Files: `lib/ui/products/`, `lib/ui/photos/`.
Notes: FotoPotong was already dark in the light design. Keep it as it is and translate only. `product_detail_screen.dart`'s hard-coded `0xFFB3261E` → `colors.danger`.

## 14e · `feature/app-dark-en-settings`
Screens: `Pengaturan` (everything except the Tampilan rows branch 13 did), `UbahUsername`, `UbahEmail`, `UbahSandi`, `KeluarKonfirmasi`, `Tentang`, `Legal`, `HapusAkun`, `HapusAkunKonfirmasi`, `Notifikasi`, `NotifikasiKosong`, `Siaran`, `SiaranTulis`, `SiaranKirim`, `SiaranTerjadwal`, `SiaranTerkirim`, `SiaranAkun`.
Files: `lib/ui/settings/`, `lib/ui/notifications/`, `lib/ui/broadcaster/`.
Notes: legal text stays lorem ipsum in both languages (one const is enough). The red `0xFFB3261E` uses go to `colors.danger`. Broadcast schedule date/time text uses `format.dart` (already localized).

## Done when (each branch)
- `flutter analyze` is clean and `flutter test` passes in the worktree.
- `grep -rn "Color(0x" <your dirs>` shows only colours that the design keeps the same in both themes, each with a one-line comment.
- Every string in your files goes through `tr` (`grep` for bare `Text('` / `'…'` labels, and explain any left in the PR notes).
