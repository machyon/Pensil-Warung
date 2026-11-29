import 'package:flutter/services.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import '../core/l10n.dart';

import '../../data/repositories/product_repository.dart';
import '../core/money_input.dart';
import '../core/theme.dart';
import '../core/widgets/buttons.dart';
import '../photos/photo_flow.dart';
import 'bulk_add_view_model.dart';

class BulkAddScreen extends StatelessWidget {
  const BulkAddScreen({super.key, this.firstName});

  /// Name typed in the search that found nothing.
  final String? firstName;

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => BulkAddViewModel(c.read<ProductRepository>(), firstName: firstName),
        child: const _Body(),
      );
}

class _Body extends StatelessWidget {
  const _Body();

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<BulkAddViewModel>();
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(4, 8, 4, 0),
                child: IconButton(
                  tooltip: context.tr('Kembali', 'Back'),
                  onPressed: () => context.pop(),
                  icon: const Icon(Icons.arrow_back_rounded),
                ),
              ),
            ),
            Expanded(
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(context.tr('Tambah barang dagangan', 'Add products to sell'),
                              style: appText(26, weight: FontWeight.w800, letterSpacing: -0.5)),
                          const SizedBox(height: 6),
                          Text(
                              context.tr('Isi nama, harga, dan stok. Satu barang sudah cukup untuk mulai.',
                                  'Fill in a name, price, and stock. One item is enough to start.'),
                              style: appText(15, color: context.colors.muted)),
                        ],
                      ),
                    ),
                    const SizedBox(height: 16),
                    Container(
                      padding: const EdgeInsets.fromLTRB(10, 4, 6, 4),
                      decoration: BoxDecoration(
                        color: context.colors.surface,
                        border: Border.all(color: context.colors.border),
                        borderRadius: BorderRadius.circular(24),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          Padding(
                            padding: const EdgeInsets.fromLTRB(0, 10, 0, 4),
                            child: Row(children: [
                              const SizedBox(width: 50),
                              Expanded(child: _head(context, context.tr('Barang', 'Item'))),
                              SizedBox(width: 108, child: _head(context, context.tr('Harga', 'Price'))),
                              SizedBox(width: 56, child: _head(context, context.tr('Stok', 'Stock'))),
                              const SizedBox(width: 36),
                            ]),
                          ),
                          for (var i = 0; i < vm.rows.length; i++) _RowView(vm.rows[i], first: i == 0),
                          InkWell(
                            onTap: vm.add,
                            child: Container(
                              height: 52,
                              decoration: BoxDecoration(border: Border(top: BorderSide(color: context.colors.border))),
                              child: Row(children: [
                                const SizedBox(width: 2),
                                const Icon(Icons.add_rounded),
                                const SizedBox(width: 10),
                                Text(context.tr('Tambah barang lain', 'Add another item'),
                                    style: appText(15, weight: FontWeight.w700)),
                              ]),
                            ),
                          ),
                        ],
                      ),
                    ),
                    if (vm.error != null)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(8, 12, 8, 0),
                        child:
                            Text(vm.error!, style: appText(14, weight: FontWeight.w700, color: context.colors.error)),
                      ),
                    const SizedBox(height: 16),
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8),
                      child: Text.rich(
                        TextSpan(style: appText(14, color: context.colors.label), children: [
                          TextSpan(text: context.tr('Stok', 'Stock'), style: appText(14, weight: FontWeight.w700)),
                          TextSpan(
                              text: context.tr(' = jumlah yang siap dijual. Jualan ditolak kalau stok tidak cukup.',
                                  ' = quantity ready to sell. A sale is rejected if stock is not enough.')),
                        ]),
                      ),
                    ),
                  ],
                ),
              ),
            ),
            Container(
              padding: const EdgeInsets.fromLTRB(24, 14, 16, 14),
              decoration: BoxDecoration(
                color: context.colors.surface,
                border: Border(top: BorderSide(color: context.colors.border)),
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(context.tr('Siap disimpan', 'Ready to save'),
                            style: appText(13, weight: FontWeight.w600, color: context.colors.muted)),
                        Text(
                            context.tr(
                                '${vm.readyCount} barang', '${vm.readyCount} ${vm.readyCount == 1 ? 'item' : 'items'}'),
                            style: appText(22, weight: FontWeight.w800, letterSpacing: -0.4)),
                      ],
                    ),
                  ),
                  SizedBox(
                    width: 140,
                    child: PrimaryButton(
                      label: context.tr('Simpan', 'Save'),
                      busy: vm.running,
                      onPressed: vm.readyCount == 0
                          ? null
                          : () async {
                              final messenger = ScaffoldMessenger.of(context);
                              if (!await vm.save() || !context.mounted) return;
                              context.pop();
                              if (vm.failedPhotos > 0) {
                                messenger.showSnackBar(SnackBar(
                                    content: Text(context.tr('Foto belum terunggah. Buka barangnya untuk coba lagi.',
                                        'Photo not uploaded yet. Open the item to try again.'))));
                              }
                            },
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _head(BuildContext context, String t) => Text(t.toUpperCase(),
      style: appText(12, weight: FontWeight.w700, color: context.colors.muted, letterSpacing: 0.4));
}

class _RowView extends StatelessWidget {
  const _RowView(this.row, {required this.first});

  final BulkRow row;
  final bool first;

  Widget _box(BuildContext context, Widget child, {bool error = false}) => Container(
        height: 44,
        alignment: Alignment.center,
        padding: const EdgeInsets.symmetric(horizontal: 8),
        decoration: BoxDecoration(
          color: context.colors.surface,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: error ? context.colors.error : context.colors.fieldBorder, width: error ? 2 : 1),
        ),
        child: child,
      );

  InputDecoration _plain(BuildContext context, String? hint) => InputDecoration(
        border: InputBorder.none,
        isCollapsed: true,
        hintText: hint,
        hintStyle: appText(16, color: context.colors.faint),
      );

  @override
  Widget build(BuildContext context) {
    final vm = context.read<BulkAddViewModel>();
    final note = row.nameError ?? row.skipNote;
    return Container(
      padding: const EdgeInsets.symmetric(vertical: 8),
      decoration: BoxDecoration(border: first ? null : Border(top: BorderSide(color: context.colors.border))),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Semantics(
                button: true,
                label: row.photo == null
                    ? context.tr('Tambah foto ${row.name}', 'Add photo for ${row.name}')
                    : context.tr('Foto ${row.name}, ketuk untuk ganti', 'Photo of ${row.name}, tap to change'),
                child: GestureDetector(
                  onTap: () async {
                    final pick = await pickProductPhoto(context,
                        name: row.name.isEmpty ? context.tr('barang', 'item') : row.name, hasPhoto: row.photo != null);
                    if (pick != null) vm.setPhoto(row, pick.bytes);
                  },
                  child: Container(
                    width: 44,
                    height: 44,
                    margin: const EdgeInsets.only(right: 6),
                    clipBehavior: Clip.antiAlias,
                    decoration: BoxDecoration(color: context.colors.chip, borderRadius: BorderRadius.circular(12)),
                    child: row.photo == null
                        ? Icon(Icons.add_a_photo_outlined, size: 20, color: context.colors.label)
                        : Image.memory(row.photo!, fit: BoxFit.cover),
                  ),
                ),
              ),
              Expanded(
                child: _box(
                  context,
                  error: row.nameError != null,
                  TextField(
                    controller: row.nameCtrl,
                    textCapitalization: TextCapitalization.sentences,
                    onChanged: (_) => vm.edited(row),
                    style: appText(15),
                    decoration: _plain(context, context.tr('Nama barang', 'Item name')),
                  ),
                ),
              ),
              const SizedBox(width: 6),
              SizedBox(
                width: 102,
                child: _box(
                    context,
                    Row(children: [
                      Text('Rp', style: appText(14, weight: FontWeight.w600, color: context.colors.muted)),
                      const SizedBox(width: 4),
                      Expanded(
                        child: TextField(
                          controller: row.priceCtrl,
                          keyboardType: TextInputType.number,
                          inputFormatters: const [RupiahInputFormatter()],
                          onChanged: (_) => vm.edited(row),
                          style: appText(16),
                          decoration: _plain(context, '0'),
                        ),
                      ),
                    ])),
              ),
              const SizedBox(width: 6),
              SizedBox(
                width: 50,
                child: _box(
                    context,
                    TextField(
                      controller: row.stockCtrl,
                      keyboardType: TextInputType.number,
                      inputFormatters: [FilteringTextInputFormatter.digitsOnly, LengthLimitingTextInputFormatter(9)],
                      textAlign: TextAlign.center,
                      onChanged: (_) => vm.edited(row),
                      style: appText(16),
                      decoration: _plain(context, '0'),
                    )),
              ),
              SizedBox(
                width: 36,
                child: IconButton(
                  tooltip: context.tr('Hapus baris', 'Remove row'),
                  padding: EdgeInsets.zero,
                  icon: Icon(Icons.close_rounded, color: context.colors.muted),
                  onPressed: () => vm.remove(row),
                ),
              ),
            ],
          ),
          if (note != null)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(note,
                  style: row.nameError != null
                      ? appText(13, weight: FontWeight.w700, color: context.colors.error)
                      : appText(13, color: context.colors.muted)),
            ),
        ],
      ),
    );
  }
}
