import 'package:material_ui/material_ui.dart';

import 'package:flutter_svg/flutter_svg.dart';

import '../l10n.dart';
import '../theme.dart';

class NavItem {
  const NavItem(this.label, this.labelEn, this.icon, {this.svg});
  final String label;
  final String labelEn;
  final IconData icon;

  /// Design icon (24x24 viewBox, `currentColor` strokes); used instead of [icon] when set.
  final String? svg;
}

String _icon(String body) =>
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" '
    'stroke-width="2" stroke-linecap="round" stroke-linejoin="round">$body</svg>';

final _box = _icon('<path d="M3 7l9-4 9 4-9 4-9-4z"/><path d="M3 7v10l9 4 9-4V7"/><path d="M12 11v10"/>');
final _pencil = _icon('<path d="M4 20h4L19 9l-4-4L4 16v4z"/><path d="M14 6l4 4"/>');
final _clock = _icon('<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>');

final userNavItems = [
  NavItem('Produk', 'Products', Icons.inventory_2_outlined, svg: _box),
  NavItem('Catat', 'Log', Icons.edit_outlined, svg: _pencil),
  NavItem('Histori', 'History', Icons.history_rounded, svg: _clock),
];

const broadcasterNavItems = [
  NavItem('Siaran', 'Broadcasts', Icons.campaign_outlined),
  NavItem('Tulis', 'Write', Icons.edit_outlined),
  NavItem('Akun', 'Account', Icons.person_outline_rounded),
];

Widget _icon20(BuildContext context, NavItem item, bool on) {
  final color = on ? context.colors.onAccent : context.colors.muted;
  return item.svg == null
      ? Icon(item.icon, size: 20, color: color)
      : SvgPicture.string(item.svg!, width: 20, height: 20, colorFilter: ColorFilter.mode(color, BlendMode.srcIn));
}

/// 64 px, white, top border; the selected tab is a yellow pill with weight 800.
class MainNav extends StatelessWidget {
  const MainNav({super.key, required this.items, required this.selected, required this.onTap});

  final List<NavItem> items;
  final int selected;
  final ValueChanged<int> onTap;

  @override
  Widget build(BuildContext context) {
    return Container(
      decoration: BoxDecoration(
        color: context.colors.surface,
        border: Border(top: BorderSide(color: context.colors.border)),
      ),
      child: SafeArea(
        top: false,
        child: SizedBox(
          height: 64,
          child: Row(
            children: [
              for (var i = 0; i < items.length; i++)
                Expanded(
                  child: Semantics(
                    button: true,
                    selected: i == selected,
                    label: context.tr(items[i].label, items[i].labelEn),
                    child: InkWell(
                      onTap: () => onTap(i),
                      child: Center(
                        child: Container(
                          height: 44,
                          padding: const EdgeInsets.symmetric(horizontal: 14),
                          decoration: BoxDecoration(
                            color: i == selected ? context.colors.accent : null,
                            borderRadius: BorderRadius.circular(22),
                          ),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              _icon20(context, items[i], i == selected),
                              const SizedBox(width: 6),
                              Text(
                                context.tr(items[i].label, items[i].labelEn),
                                style: appText(13,
                                    weight: i == selected ? FontWeight.w800 : FontWeight.w600,
                                    color: i == selected ? context.colors.onAccent : context.colors.muted),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
