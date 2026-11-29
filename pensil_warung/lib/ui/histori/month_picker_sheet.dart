import 'package:material_ui/material_ui.dart';

import '../core/format.dart';
import '../core/l10n.dart';
import '../core/theme.dart';
import '../core/widgets/app_sheet.dart';
import '../core/widgets/buttons.dart';
import 'histori_view_model.dart';

const _short = ['Jan', 'Feb', 'Mar', 'Apr', 'Mei', 'Jun', 'Jul', 'Agu', 'Sep', 'Okt', 'Nov', 'Des'];

/// [14] `PilihBulan`. Months outside [first]..[last] (both `YYYY-MM`) are struck through.
Future<String?> showMonthPicker(BuildContext context, {required String selected, required String first, required String last}) =>
    showAppSheet<String>(context, builder: (_) => _MonthPicker(selected: selected, first: first, last: last));

class _MonthPicker extends StatefulWidget {
  const _MonthPicker({required this.selected, required this.first, required this.last});
  final String selected, first, last;

  @override
  State<_MonthPicker> createState() => _MonthPickerState();
}

class _MonthPickerState extends State<_MonthPicker> {
  late int _sel = monthIndex(widget.selected);
  late int _year = _sel ~/ 12;

  @override
  Widget build(BuildContext context) {
    final min = monthIndex(widget.first), max = monthIndex(widget.last);
    final firstLabel = monthYear(min ~/ 12, min % 12 + 1);
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(children: [
          IconButton(
            tooltip: context.tr('Tahun sebelumnya', 'Previous year'),
            onPressed: _year * 12 > min ? () => setState(() => _year--) : null,
            icon: const Icon(Icons.chevron_left),
          ),
          Expanded(child: Text('$_year', textAlign: TextAlign.center, style: appText(20, weight: FontWeight.w800))),
          IconButton(
            tooltip: context.tr('Tahun berikutnya', 'Next year'),
            onPressed: (_year + 1) * 12 <= max ? () => setState(() => _year++) : null,
            icon: const Icon(Icons.chevron_right),
          ),
        ]),
        const SizedBox(height: 8),
        GridView.count(
          crossAxisCount: 3,
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          mainAxisSpacing: 8,
          crossAxisSpacing: 8,
          childAspectRatio: 2.2,
          children: [
            for (var i = 0; i < 12; i++) _cell(i, _year * 12 + i, min, max),
          ],
        ),
        const SizedBox(height: 16),
        Text(context.tr('Catatan dimulai $firstLabel. Bulan yang belum lewat belum bisa dipilih.', 'Records start in $firstLabel. Months that have not passed cannot be chosen yet.'),
            style: appText(13, color: context.colors.label)),
        const SizedBox(height: 16),
        Row(children: [
          Expanded(flex: 2, child: SecondaryButton(label: context.tr('Batal', 'Cancel'), onPressed: () => Navigator.pop(context))),
          const SizedBox(width: 12),
          Expanded(
            flex: 3,
            child: PrimaryButton(
              label: _sel == max ? context.tr('Lihat bulan ini', 'View this month') : context.tr('Lihat ${monthNames[_sel % 12]}', 'View ${monthNames[_sel % 12]}'),
              onPressed: () => Navigator.pop(context, monthKey(_sel)),
            ),
          ),
        ]),
      ],
    );
  }

  Widget _cell(int i, int t, int min, int max) {
    final disabled = t < min || t > max, on = t == _sel, current = t == max;
    return Semantics(
      button: true,
      selected: on,
      enabled: !disabled,
      label: '${monthNames[i]} ${t ~/ 12}${disabled ? context.tr(', belum bisa dipilih', ', not available yet') : ''}',
      child: InkWell(
        borderRadius: BorderRadius.circular(16),
        onTap: disabled ? null : () => setState(() => _sel = t),
        child: Container(
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: on ? context.colors.accent : disabled ? context.colors.paper : context.colors.surface,
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: current ? context.colors.ink : on ? context.colors.accent : context.colors.border, width: current ? 2 : 1),
          ),
          child: Text(
            context.isEn ? monthNames[i].substring(0, 3) : _short[i],
            style: appText(16,
                weight: on || current ? FontWeight.w800 : FontWeight.w600,
                color: on ? context.colors.onAccent : disabled ? context.colors.faint : context.colors.ink)
                .copyWith(decoration: disabled ? TextDecoration.lineThrough : null),
          ),
        ),
      ),
    );
  }
}
