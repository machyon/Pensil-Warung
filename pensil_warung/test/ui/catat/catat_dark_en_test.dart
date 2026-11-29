import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pensil_warung/data/api_client.dart';
import 'package:pensil_warung/data/repositories/catat_repository.dart';
import 'package:pensil_warung/data/repositories/product_repository.dart';
import 'package:pensil_warung/data/repositories/transaction_repository.dart';
import 'package:pensil_warung/data/session.dart';
import 'package:pensil_warung/domain/product.dart';
import 'package:pensil_warung/ui/catat/catat_screen.dart';
import 'package:pensil_warung/ui/catat/catat_view_model.dart';
import 'package:pensil_warung/ui/core/l10n.dart';
import 'package:pensil_warung/ui/core/theme.dart';
import 'package:pensil_warung/ui/notifications/notification_feed.dart';
import 'package:provider/provider.dart';

import '../../support/feed.dart';

void main() {
  setUp(() => appEnglish = true);
  tearDown(() => appEnglish = false);

  testWidgets('Catat in dark + English: title, parsed rows, fix action and total bar', (tester) async {
    final api = ApiClient(baseUrl: 'http://x', client: MockClient((_) async => http.Response('{}', 500)));
    final products = ProductRepository(api)
      ..items = const [Product(id: 5, name: 'Nasi goreng', price: 15000, stock: 18)]
      ..loaded = true;
    final vm = CatatViewModel(CatatRepository(api, products), products, TransactionRepository(api, products));
    addTearDown(vm.dispose);
    final feed = await testFeed();
    vm.setText('nasi goreng 25');

    await tester.pumpWidget(MultiProvider(
      providers: [
        ChangeNotifierProvider.value(value: vm),
        ChangeNotifierProvider.value(value: products),
        ChangeNotifierProvider<NotificationFeed>.value(value: feed),
        ChangeNotifierProvider(create: (_) => Session()),
      ],
      child: MaterialApp(
        theme: buildTheme(Brightness.dark),
        locale: const Locale('en'),
        home: const Scaffold(body: CatatScreen()),
      ),
    ));
    await tester.pump();

    expect(find.text('Log'), findsOneWidget);
    expect(find.text('PARSED · 1 TO CHECK'), findsOneWidget);
    expect(find.text('Only 18 in stock, 7 short'), findsOneWidget);
    expect(find.text('Sell 18 only'), findsOneWidget);
    expect(find.text('Fix 1 line first'), findsOneWidget);
    expect(find.text('Save'), findsOneWidget);

    await tester.tap(find.text('Sell 18 only'));
    await tester.pump();
    expect(find.text('Sales total'), findsOneWidget);
    expect(find.textContaining('left in stock'), findsWidgets);
  });
}
