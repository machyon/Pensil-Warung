import 'package:flutter_test/flutter_test.dart';
import 'package:pensil_warung/catat/linter.dart';
import 'package:pensil_warung/domain/product.dart';

void main() {
  const products = [
    Product(id: 1, name: 'Nasi goreng', price: 15000, stock: 18),
    Product(id: 2, name: 'Es teh manis', price: 5000, stock: 35),
  ];
  String msg(String text, {bool en = true}) => lint(text, products, en: en).lines.first.message;

  test('English line messages, Indonesian command words kept', () {
    expect(msg('nasi goreng 25'), 'Only 18 in stock, 7 short');
    expect(msg('es teh manis'), 'Quantity not written, counted as 1');
    expect(msg('es teh manih 2'), 'Item not found in your product list');
    expect(msg('buat produk kerupuk'), 'Price not written yet');
    expect(msg('buat produk kerupuk harga 2.5'), 'Price must be a whole number');
    expect(msg('buat produk kerupuk harga 2000 stok'), 'Stock not written yet');
    expect(msg('tambah stok nasi goreng'), 'Quantity not written yet');
    expect(msg('tambah stok nasi goreng 2'), 'Stock is now 20');
    expect(msg('hapus'), 'Item name not written yet');
    expect(lint('buat produk kerupuk harga', products, en: true).lines.single.hint,
        'buat produk kerupuk harga 2000 stok 30');
  });

  test('English fix labels', () {
    final fixes = lint('nasi goreng 25', products, en: true).lines.single.fixes.map((f) => f.label);
    expect(fixes, ['Sell 18 only', 'Add 7 to stock first']);
    final nf = lint('es teh manih 2', products, en: true).lines.single.fixes.map((f) => f.label);
    expect(nf, ['Change to Es teh manis', 'Make it a new item']);
    expect(lint('es teh manih 2', products).lines.single.fixes.first.label, 'Ganti jadi Es teh manis');
  });

  test('server line errors are mapped by code in English, with the server text as fallback', () {
    final r = lint('nasi goreng 1\nes teh manis 2', products, en: true);
    final m = mapServerLines(r, [
      {'line_no': 1, 'code': 'stock_insufficient', 'message': 'Stok tidak cukup.'},
      {'line_no': 2, 'code': 'brand_new_code', 'message': 'Pesan baru.'},
    ], en: true);
    expect(m.lines.map((l) => l.message), ['Not enough stock.', 'Pesan baru.']);
  });
}
