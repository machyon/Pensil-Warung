import 'package:intl/intl.dart';

import 'l10n.dart';

const _dayId = ['Senin', 'Selasa', 'Rabu', 'Kamis', 'Jumat', 'Sabtu', 'Minggu'];
const _dayEn = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const _monthId = [
  'Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni',
  'Juli', 'Agustus', 'September', 'Oktober', 'November', 'Desember',
];
const _monthEn = [
  'January', 'February', 'March', 'April', 'May', 'June',
  'July', 'August', 'September', 'October', 'November', 'December',
];

/// Day and month names follow the app language (`appEnglish`).
List<String> get dayNames => appEnglish ? _dayEn : _dayId;
List<String> get monthNames => appEnglish ? _monthEn : _monthId;

final _grouped = NumberFormat.decimalPattern('id_ID');

/// 15000 -> `Rp15.000`. Whole rupiah only.
String rupiah(int n) => n < 0 ? '-Rp${_grouped.format(-n)}' : 'Rp${_grouped.format(n)}';

/// 887000 -> `887rb`, 1234567 -> `1,2jt`, 28700000 -> `28,7jt`; English `887k`, `1.2M`, `28.7M`.
String rupiahCompact(int n) {
  if (n < 0) return '-${rupiahCompact(-n)}';
  if (n < 1000) return '$n';
  final rb = (n + 500) ~/ 1000;
  if (rb < 1000) return appEnglish ? '${rb}k' : '${rb}rb';
  final tenths = (n + 50000) ~/ 100000; // millions with one decimal
  final whole = tenths ~/ 10, frac = tenths % 10;
  if (appEnglish) return frac == 0 ? '${whole}M' : '$whole.${frac}M';
  return frac == 0 ? '${whole}jt' : '$whole,${frac}jt';
}

/// The API sends UTC; WIB is a fixed +07:00 (no DST). The result's fields are
/// the WIB wall clock (it is flagged UTC only so no local zone is applied again).
DateTime wib(DateTime t) => t.toUtc().add(const Duration(hours: 7));

String two(int n) => n.toString().padLeft(2, '0');

/// `08.05`, English `08:05`
String wibTime(DateTime t) {
  final w = wib(t);
  return '${two(w.hour)}${appEnglish ? ':' : '.'}${two(w.minute)}';
}

/// `Kamis, 26 November 2026`
String wibDate(DateTime t) {
  final w = wib(t);
  return '${dayNames[w.weekday - 1]}, ${w.day} ${monthNames[w.month - 1]} ${w.year}';
}

/// `Selasa, 17 Nov 2026`
String wibDateShort(DateTime t) {
  final w = wib(t);
  return '${dayNames[w.weekday - 1]}, ${w.day} ${monthNames[w.month - 1].substring(0, 3)} ${w.year}';
}

/// `2026-11-26`, the WIB date sent as `date=`.
String wibIsoDate(DateTime t) {
  final w = wib(t);
  return '${w.year}-${two(w.month)}-${two(w.day)}';
}

/// `November 2026`
String monthYear(int year, int month) => '${monthNames[month - 1]} $year';

/// `Hari ini, 14.32`, `Kemarin, 21.40`, `Sen, 16 Nov, 08.00` (WIB). [now] is for tests.
String wibRelative(DateTime t, {DateTime? now}) {
  final w = wib(t), n = wib(now ?? DateTime.now());
  final days = DateTime.utc(n.year, n.month, n.day).difference(DateTime.utc(w.year, w.month, w.day)).inDays;
  final time = wibTime(t);
  if (days == 0) return '${appEnglish ? 'Today' : 'Hari ini'}, $time';
  if (days == 1) return '${appEnglish ? 'Yesterday' : 'Kemarin'}, $time';
  return '${dayNames[w.weekday - 1].substring(0, 3)}, ${w.day} ${monthNames[w.month - 1].substring(0, 3)}, $time';
}

/// `Baru saja`, `5 menit lalu`, then [wibRelative]. [now] is for tests.
String timeAgo(DateTime t, {DateTime? now}) {
  final mins = (now ?? DateTime.now()).difference(t).inMinutes;
  if (mins < 1) return appEnglish ? 'Just now' : 'Baru saja';
  if (mins < 60) return appEnglish ? '$mins min ago' : '$mins menit lalu';
  return wibRelative(t, now: now);
}

/// `15000` -> `15.000`, the Rp field's text.
String groupedDigits(int n) => _grouped.format(n);

/// `2026-11-17` (a WIB date) -> the instant it starts, for the helpers above.
DateTime parseIsoDate(String iso) => DateTime.parse('${iso}T00:00:00+07:00');

/// `Sen, 16 Nov`
String dayShort(String iso) {
  final w = wib(parseIsoDate(iso));
  return '${dayNames[w.weekday - 1].substring(0, 3)}, ${w.day} ${monthNames[w.month - 1].substring(0, 3)}';
}

/// `Selasa, 17 November 2026`
String dayLong(String iso) => wibDate(parseIsoDate(iso));

/// 8.0 -> `8`, 23.4 -> `23,4` (`23.4` in English; a percentage the API rounded to one decimal).
String percent(double p) {
  final t = p.toStringAsFixed(1);
  return (t.endsWith('.0') ? t.substring(0, t.length - 2) : t).replaceFirst('.', appEnglish ? '.' : ',');
}

/// `Okt` for `2026-10`.
String monthShort(String ym) => monthNames[int.parse(ym.substring(5, 7)) - 1].substring(0, 3);

/// Days in `2026-10`.
int daysInMonth(String ym) => DateTime.utc(int.parse(ym.substring(0, 4)), int.parse(ym.substring(5, 7)) + 1, 0).day;

/// How long until [t]: `6j 12m lagi`, `2 hari lagi`; [long] gives `6 jam 12 menit lagi`. [now] is for tests.
String untilText(DateTime t, {DateTime? now, bool long = false}) {
  final mins = t.difference(now ?? DateTime.now()).inMinutes.clamp(1, 1 << 30);
  final h = mins ~/ 60, m = mins % 60;
  if (h >= 24) return appEnglish ? '${h ~/ 24} days left' : '${h ~/ 24} hari lagi';
  final parts = [
    if (h > 0) long ? (appEnglish ? '$h hr' : '$h jam') : (appEnglish ? '${h}h' : '${h}j'),
    if (m > 0) long ? (appEnglish ? '$m min' : '$m menit') : '${m}m',
  ];
  return appEnglish ? '${parts.join(' ')} left' : '${parts.join(' ')} lagi';
}
