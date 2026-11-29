import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pensil_warung/data/api_client.dart';
import 'package:pensil_warung/data/repositories/product_repository.dart';
import 'package:pensil_warung/data/repositories/transaction_repository.dart';
import 'package:pensil_warung/data/session.dart';
import 'package:pensil_warung/domain/analytics.dart';
import 'package:pensil_warung/domain/product.dart';
import 'package:pensil_warung/ui/core/l10n.dart';
import 'package:pensil_warung/ui/core/theme.dart';
import 'package:pensil_warung/ui/histori/analitik_view.dart';
import 'package:pensil_warung/ui/histori/detail_screen.dart';
import 'package:provider/provider.dart';

Map<String, Object?> _item(int id, int productId, String name, int price, int qty) => {
      'id': id,
      'line_no': 1,
      'product_id': productId,
      'product_name': name,
      'unit_price': price,
      'quantity': qty,
      'line_total': price * qty,
    };

void main() {
  setUp(() => appEnglish = true);
  tearDown(() => appEnglish = false);

  testWidgets('detail renders in dark + English', (tester) async {
    final tx = {
      'id': 12,
      'raw_text': 'nasi goreng 2',
      'total': 30000,
      'status': 'completed',
      'occurred_at': '2026-11-17T07:32:00Z',
      'voided_at': null,
      'void_reason': null,
      'replaces_id': null,
      'replaced_by_id': null,
      'history': [],
      'items': [_item(41, 5, 'Nasi goreng', 15000, 2)],
    };
    final api = ApiClient(
      baseUrl: 'http://x',
      client:
          MockClient((_) async => http.Response(jsonEncode(tx), 200, headers: {'content-type': 'application/json'})),
    );
    final products = ProductRepository(api)
      ..items = const [Product(id: 5, name: 'Nasi goreng', price: 15000, stock: 18)]
      ..loaded = true;
    await tester.pumpWidget(MultiProvider(
      providers: [
        ChangeNotifierProvider.value(value: products),
        ChangeNotifierProvider.value(value: TransactionRepository(api, products)),
        ChangeNotifierProvider(create: (_) => Session()),
      ],
      child: MaterialApp(
        theme: buildTheme(Brightness.dark),
        themeMode: ThemeMode.dark,
        locale: const Locale('en'),
        home: const DetailScreen(id: 12),
      ),
    ));
    await tester.pumpAndSettle();
    expect(find.text('Transaction'), findsOneWidget);
    expect(find.text('Never edited'), findsOneWidget);
    expect(find.text('Void'), findsOneWidget);
    expect(find.text('Edit'), findsOneWidget);
  });

  group('English sentences', () {
    MonthSummary month({double? changePct = 8.2}) => MonthSummary.fromJson({
          'month': '2026-11',
          'revenue': 18175000,
          'transaction_count': 641,
          'through_day': 17,
          'previous': {'month': '2026-10', 'revenue': 16800000, 'change_pct': changePct},
          'trend': [],
          'weekday_avg': null,
          'top_items': [],
        });

    test('comparison line', () {
      expect(comparisonLine(month(), en: true), '▲ 8.2% vs 1–17 Oct · 641 transactions');
      expect(comparisonLine(month(changePct: null), en: true), '641 transactions');
    });

    test('top sentence is built whole per language', () {
      final top = [
        const TopItem(productId: 1, name: 'Sweet iced tea', qty: 512, revenue: 2560000, stock: 37),
        const TopItem(productId: 2, name: 'Fried rice', qty: 398, revenue: 5970000, stock: 18),
      ];
      expect(topItemsSentence(top, 18175000, en: true),
          'Fried rice brings in 33% of sales, even though Sweet iced tea sells the most units.');
      expect(
          topItemsSentence(top.take(1).toList(), 18175000, en: true), 'Sweet iced tea is the best seller this month.');
    });

    test('weekday names follow the language', () {
      expect(weekdayStats([887000, 1000000, 973000, 920000, 1200000, 1400000, 1100000]).best, 'Saturday');
    });
  });
}
