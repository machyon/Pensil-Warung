import 'package:flutter/foundation.dart';

import '../../data/api_exception.dart';
import '../../data/repositories/product_repository.dart';
import '../../domain/product.dart';
import '../core/money_input.dart';
import '../../data/api_error_text.dart';
import '../core/l10n.dart';

class ProductEditViewModel extends ChangeNotifier {
  ProductEditViewModel(this._repo, this.product);

  final ProductRepository _repo;
  final Product product;

  bool running = false;
  String? nameError;
  late String? photoUrl = product.photoUrl;

  Future<void> refreshPhoto() async {
    try {
      photoUrl = (await _repo.get(product.id)).photoUrl;
      notifyListeners();
    } catch (_) {}
  }

  String? error;

  String name = '';
  String price = '';
  String stock = '';

  int? get newPrice => parseRupiah(price);

  /// "Semula Rp15.000..." shows only when the price differs.
  bool get priceChanged => newPrice != null && newPrice != product.price;

  void edited() {
    if (nameError == null && error == null) return;
    nameError = null;
    error = null;
    notifyListeners();
  }

  /// True when saved (or nothing to save).
  Future<bool> save() async {
    if (running) return false;
    final n = name.trim();
    final pr = newPrice, st = int.tryParse(stock);
    if (n.isEmpty) {
      nameError = appEnglish ? 'Item name cannot be empty.' : 'Nama barang tidak boleh kosong.';
      notifyListeners();
      return false;
    }
    if (pr == null || st == null) {
      error = appEnglish ? 'Price and stock are required.' : 'Harga dan stok harus diisi.';
      notifyListeners();
      return false;
    }
    final changed = n != product.name || pr != product.price || st != product.stock;
    if (!changed) return true;
    running = true;
    nameError = error = null;
    notifyListeners();
    try {
      await _repo.update(
        product.id,
        name: n != product.name ? n : null,
        price: pr != product.price ? pr : null,
        stock: st != product.stock ? st : null,
      );
      return true;
    } on ApiException catch (e) {
      if (e.code == 'name_taken' || e.code == 'invalid_name') {
        nameError = errorText(e, en: appEnglish);
      } else {
        error = errorText(e, en: appEnglish);
      }
      return false;
    } on NetworkException {
      error = errorText(const NetworkException(), en: appEnglish);
      return false;
    } finally {
      running = false;
      notifyListeners();
    }
  }
}
