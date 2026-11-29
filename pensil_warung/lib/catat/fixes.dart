import 'parser.dart';
import 'result.dart';

String _replaceLine(String text, int lineNo, String line) {
  final rows = text.split('\n');
  if (lineNo - 1 < rows.length) rows[lineNo - 1] = line;
  return rows.join('\n');
}

/// The line again with its name and/or quantity swapped.
String _rebuild(Parsed p, {String? name, int? qty}) {
  final tail = p.tokens.sublist(p.nameTo);
  return [
    ...p.tokens.sublist(0, p.nameFrom),
    name ?? p.name,
    if (qty != null) qty.toString(),
    ...(qty != null && p.qtyIdx != null ? tail.sublist(1) : tail),
  ].join(' ');
}

List<Fix> notFoundFixes(int lineNo, Parsed p, String? suggestion, {bool en = false}) {
  final name = p.name;
  final prefix = 'buat produk $name harga ';
  return [
    if (suggestion != null)
      Fix(pick(en, 'Ganti jadi $suggestion', 'Change to $suggestion'), (t) => _replaceLine(t, lineNo, _rebuild(p, name: suggestion))),
    if (p.kind == LineKind.sale || p.kind == LineKind.restock)
      Fix(
        pick(en, 'Jadikan barang baru', 'Make it a new item'),
        (t) => _replaceLine(t, lineNo, '$prefix stok '),
        cursorAt: (t) {
          final rows = t.split('\n');
          return rows.take(lineNo - 1).fold(0, (s, r) => s + r.length + 1) + prefix.length;
        },
      ),
  ];
}

List<Fix> stockFixes(int lineNo, Parsed p, String name, int stock, int missing, {bool en = false}) => [
      if (stock > 0) Fix(pick(en, 'Jual $stock saja', 'Sell $stock only'), (t) => _replaceLine(t, lineNo, _rebuild(p, name: name, qty: stock))),
      Fix(pick(en, 'Tambah stok $missing dulu', 'Add $missing to stock first'), (t) {
        final rows = t.split('\n')..insert(lineNo - 1, 'tambah stok $name $missing');
        return rows.join('\n');
      }),
    ];

List<Fix> adjustFixes(int lineNo, Parsed p, int stock, {bool en = false}) => [
      if (stock > 0) Fix(pick(en, 'Keluarkan $stock saja', 'Take out $stock only'), (t) => _replaceLine(t, lineNo, _rebuild(p, qty: stock))),
    ];
