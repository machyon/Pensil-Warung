import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';
import '../core/l10n.dart';

import '../../data/repositories/product_repository.dart';
import '../../domain/product.dart';
import '../core/format.dart';
import '../core/theme.dart';
import '../core/widgets/app_header.dart';
import '../core/widgets/error_view.dart';
import '../core/widgets/product_avatar.dart';
import '../photos/photo_flow.dart';
import 'product_actions.dart';
import 'product_detail_view_model.dart';

class ProductDetailScreen extends StatelessWidget {
  const ProductDetailScreen({super.key, required this.id, this.initial});

  final int id;
  final Product? initial;

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider(
        create: (c) => ProductDetailViewModel(c.read<ProductRepository>(), id, initial),
        child: const _Body(),
      );
}

class _Body extends StatefulWidget {
  const _Body();

  @override
  State<_Body> createState() => _BodyState();
}

class _BodyState extends State<_Body> {
  final _scroll = ScrollController();

  @override
  void initState() {
    super.initState();
    _scroll.addListener(() {
      if (_scroll.position.extentAfter < 300) context.read<ProductDetailViewModel>().loadMore();
    });
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vm = context.watch<ProductDetailViewModel>();
    final p = vm.product;
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            const BackHeader(title: ''),
            Expanded(
              child: p == null
                  ? (vm.error != null
                      ? ErrorView(error: vm.error!, onRetry: vm.load)
                      : const Center(child: CircularProgressIndicator()))
                  : ListView(
                      controller: _scroll,
                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                      children: [
                        Padding(
                          padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
                          child: Row(
                            children: [
                              Semantics(
                                button: true,
                                label: p.photoUrl == null
                                    ? context.tr('Tambah foto ${p.name}', 'Add photo for ${p.name}')
                                    : context.tr('Ganti foto ${p.name}', 'Change photo for ${p.name}'),
                                child: GestureDetector(
                                  onTap: () async {
                                    if (await changeProductPhoto(context, p)) vm.refreshProduct();
                                  },
                                  child: Stack(
                                    clipBehavior: Clip.none,
                                    children: [
                                      ProductAvatar(
                                        name: p.name,
                                        photoUrl: p.photoUrl,
                                        size: 96,
                                        onPhotoError: vm.photoFailed,
                                      ),
                                      Positioned(
                                        right: -4,
                                        bottom: -4,
                                        child: Container(
                                          width: 32,
                                          height: 32,
                                          decoration: BoxDecoration(
                                            color: context.colors.accent,
                                            shape: BoxShape.circle,
                                            border: Border.all(color: context.colors.paper, width: 2),
                                          ),
                                          child: Icon(Icons.photo_camera_outlined,
                                              size: 18, color: context.colors.onAccent),
                                        ),
                                      ),
                                    ],
                                  ),
                                ),
                              ),
                              const SizedBox(width: 16),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(p.name, style: appText(28, weight: FontWeight.w800, letterSpacing: -0.5)),
                                    Text(rupiah(p.price), style: appText(20, weight: FontWeight.w700)),
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                        if (vm.photoPending)
                          Padding(
                            padding: const EdgeInsets.only(bottom: 10),
                            child: Container(
                              padding: const EdgeInsets.fromLTRB(14, 6, 6, 6),
                              decoration:
                                  BoxDecoration(color: context.colors.errorBg, borderRadius: BorderRadius.circular(16)),
                              child: Row(children: [
                                Expanded(
                                    child: Text(context.tr('Foto belum terunggah', 'Photo not uploaded yet'),
                                        style: appText(14, weight: FontWeight.w700, color: context.colors.error))),
                                TextButton(
                                  onPressed: vm.retrying ? null : vm.retryPhoto,
                                  child: Text(
                                      vm.retrying
                                          ? context.tr('Mengunggah...', 'Uploading...')
                                          : context.tr('Coba lagi', 'Try again'),
                                      style: appText(14, weight: FontWeight.w800, color: context.colors.error)),
                                ),
                              ]),
                            ),
                          ),
                        Row(children: [
                          Expanded(child: _Stat(context.tr('Stok sekarang', 'Current stock'), '${p.stock}')),
                          const SizedBox(width: 10),
                          Expanded(
                              child: _Stat(
                                  context.tr('Terjual bulan ini', 'Sold this month'), vm.sold?.toString() ?? '–')),
                        ]),
                        const SizedBox(height: 10),
                        _Stat(
                          context.tr('Pendapatan bulan ini', 'Revenue this month'),
                          vm.revenue == null ? '–' : rupiah(vm.revenue!),
                          size: 22,
                          trailing:
                              vm.rank == null ? null : context.tr('Terlaris ke-${vm.rank}', '#${vm.rank} top seller'),
                        ),
                        const SizedBox(height: 16),
                        Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 8),
                          child: Text(context.tr('RIWAYAT STOK', 'STOCK HISTORY'),
                              style: appText(13,
                                  weight: FontWeight.w700, color: context.colors.muted, letterSpacing: 0.4)),
                        ),
                        const SizedBox(height: 8),
                        Container(
                          decoration: BoxDecoration(
                            color: context.colors.surface,
                            border: Border.all(color: context.colors.border),
                            borderRadius: BorderRadius.circular(24),
                          ),
                          child: Column(
                            children: [
                              for (var i = 0; i < vm.movements.length; i++)
                                _MovementRow(vm.movements[i], first: i == 0),
                              if (vm.loadingMore)
                                const Padding(padding: EdgeInsets.all(12), child: CircularProgressIndicator()),
                            ],
                          ),
                        ),
                      ],
                    ),
            ),
            if (p != null)
              Container(
                padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
                decoration: BoxDecoration(
                  color: context.colors.surface,
                  border: Border(top: BorderSide(color: context.colors.border)),
                ),
                child: Row(
                  children: [
                    Expanded(
                      flex: 10,
                      child: _BarButton(
                        label: context.tr('Hapus', 'Delete'),
                        fg: context.colors.danger,
                        bg: context.colors.surface,
                        bordered: true,
                        onTap: () => confirmDeleteProduct(context, p, sold: vm.sold),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      flex: 13,
                      child: _BarButton(
                        label: context.tr('Ubah', 'Edit'),
                        fg: context.colors.onAccent,
                        bg: context.colors.accent,
                        icon: Icons.edit_outlined,
                        onTap: () async {
                          await context.push('/produk/${p.id}/ubah', extra: p);
                          if (context.mounted) vm.load();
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
}

class _Stat extends StatelessWidget {
  const _Stat(this.label, this.value, {this.size = 26, this.trailing});

  final String label;
  final String value;
  final double size;
  final String? trailing;

  @override
  Widget build(BuildContext context) => Container(
        width: double.infinity,
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
        decoration: BoxDecoration(
          color: context.colors.surface,
          border: Border.all(color: context.colors.border),
          borderRadius: BorderRadius.circular(20),
        ),
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(label, style: appText(13, weight: FontWeight.w600, color: context.colors.muted)),
                  Text(value, style: appText(size, weight: FontWeight.w800, letterSpacing: -0.5)),
                ],
              ),
            ),
            if (trailing != null)
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                decoration: BoxDecoration(color: context.colors.chip, borderRadius: BorderRadius.circular(12)),
                child: Text(trailing!, style: appText(13, weight: FontWeight.w700, color: context.colors.label)),
              ),
          ],
        ),
      );
}

class _MovementRow extends StatelessWidget {
  const _MovementRow(this.m, {required this.first});

  final StockMovement m;
  final bool first;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        decoration: BoxDecoration(border: first ? null : Border(top: BorderSide(color: context.colors.border))),
        child: Row(
          children: [
            Container(
              width: 32,
              height: 32,
              decoration: BoxDecoration(color: context.colors.chip, shape: BoxShape.circle),
              child: Icon(m.delta >= 0 ? Icons.add_rounded : Icons.remove_rounded, size: 18),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(_movementLabel(context, m), style: appText(15, weight: FontWeight.w700)),
                  Text(wibRelative(m.createdAt), style: appText(13, color: context.colors.muted)),
                ],
              ),
            ),
            Text(m.delta > 0 ? '+${m.delta}' : '−${m.delta.abs()}', style: appText(15, weight: FontWeight.w700)),
          ],
        ),
      );
}

String _movementLabel(BuildContext context, StockMovement m) {
  final base = switch (m.reason) {
    'initial' => context.tr('Stok awal', 'Initial stock'),
    'restock' => context.tr('Stok masuk', 'Stock in'),
    'adjustment' => context.tr('Stok keluar', 'Stock out'),
    'sale' => context.tr('Terjual', 'Sold'),
    'void_sale' => context.tr('Batal jual', 'Sale voided'),
    _ => m.reason,
  };
  final n = m.note?.trim();
  return m.reason == 'adjustment' && n != null && n.isNotEmpty ? '$base · $n' : base;
}

class _BarButton extends StatelessWidget {
  const _BarButton({
    required this.label,
    required this.fg,
    required this.bg,
    required this.onTap,
    this.bordered = false,
    this.icon,
  });

  final String label;
  final Color fg, bg;
  final bool bordered;
  final IconData? icon;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => SizedBox(
        height: 56,
        child: Material(
          color: bg,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(18),
            side: bordered ? BorderSide(color: context.colors.border) : BorderSide.none,
          ),
          child: InkWell(
            borderRadius: BorderRadius.circular(18),
            onTap: onTap,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                if (icon != null) ...[Icon(icon, color: fg, size: 20), const SizedBox(width: 8)],
                Text(label, style: appText(16, weight: FontWeight.w700, color: fg)),
              ],
            ),
          ),
        ),
      );
}
