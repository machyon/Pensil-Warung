import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pensil_warung/data/api_client.dart';
import 'package:pensil_warung/data/repositories/product_repository.dart';
import 'package:pensil_warung/data/session.dart';
import 'package:pensil_warung/ui/core/l10n.dart';
import 'package:pensil_warung/ui/core/theme.dart';
import 'package:pensil_warung/ui/products/bulk_add_view_model.dart';
import 'package:pensil_warung/ui/products/product_list_screen.dart';
import 'package:provider/provider.dart';

import '../../support/feed.dart';

http.Response _json(Object body) =>
    http.Response(jsonEncode(body), 200, headers: {'content-type': 'application/json'});

void main() {
  setUp(() => appEnglish = true);
  tearDown(() => appEnglish = false);

  testWidgets('dark + English: product list', (tester) async {
    final repo = ProductRepository(ApiClient(
      baseUrl: 'http://x',
      client: MockClient((_) async => _json({
            'items': [
              {'id': 1, 'name': 'Nasi goreng', 'price': 15000, 'stock': 18, 'photo_url': null},
              {'id': 2, 'name': 'Es teh manis', 'price': 5000, 'stock': 37, 'photo_url': null},
            ],
            'count': 2,
          })),
    ));
    final feed = await testFeed();
    await tester.pumpWidget(MultiProvider(
      providers: [
        ChangeNotifierProvider.value(value: repo),
        ChangeNotifierProvider.value(value: feed),
        ChangeNotifierProvider(create: (_) => Session()),
      ],
      child: MaterialApp(
        theme: buildTheme(Brightness.dark),
        locale: const Locale('en'),
        home: const Scaffold(body: ProductListScreen()),
      ),
    ));
    await tester.pumpAndSettle();
    expect(find.text('Products'), findsOneWidget);
    expect(find.text('2 products'), findsOneWidget);
    expect(find.text('Stock 18'), findsOneWidget);
    expect(find.text('Add'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'bakso');
    await tester.pump();
    expect(find.text('"bakso" not found'), findsOneWidget);
    expect(find.text('Add "bakso"'), findsOneWidget);
  });

  test('bulk add skip note is English', () {
    final r = BulkRow('Kerupuk');
    expect(r.skipNote, 'No price yet, so it is not saved yet.');
    r.dispose();
  });
}
