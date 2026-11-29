import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pensil_warung/catat/parser.dart';
import 'package:pensil_warung/data/repositories/catat_repository.dart';
import 'package:pensil_warung/domain/transaction.dart';
import 'package:pensil_warung/ui/catat/catat_view_model.dart';
import 'package:pensil_warung/ui/catat/saved_card.dart';
import 'package:pensil_warung/ui/core/l10n.dart';
import 'package:pensil_warung/catat/result.dart';
import 'package:pensil_warung/ui/catat/catat_results.dart';

void main() {
  LintResult r(int errors, int warnings) => LintResult.fromLines([
        for (var i = 0; i < errors; i++)
          LineResult(lineNo: i + 1, raw: 'x', kind: LineKind.sale, status: LineStatus.error, message: 'm'),
        for (var i = 0; i < warnings; i++)
          LineResult(lineNo: 10 + i, raw: 'x', kind: LineKind.sale, status: LineStatus.warning, message: 'm'),
      ]);

  testWidgets('English saved card: 1 transaction, 2 transactions', (tester) async {
    appEnglish = true;
    addTearDown(() => appEnglish = false);
    final tx = SavedTransaction.fromJson({
      'id': 1, 'total': 5000, 'occurred_at': '2026-11-26T08:00:00Z',
      'items': [{'product_name': 'Es teh', 'quantity': 1}],
    });
    for (final (n, text) in [(1, 'Today: 1 transaction ·'), (2, 'Today: 2 transactions ·')]) {
      await tester.pumpWidget(MaterialApp(
        locale: const Locale('en'),
        home: Scaffold(
          body: SavedCardView(
            saved: SavedCard(tx: tx, rawText: 'es teh', undoable: true, today: DaySummary(n, 5000)),
          ),
        ),
      ));
      expect(find.textContaining(text), findsOneWidget);
    }
  });

  test('English header counts use singular and plural', () {
    expect(resultHeader(r(1, 1), en: true), 'Parsed · 1 error · 1 warning');
    expect(resultHeader(r(3, 2), en: true), 'Parsed · 3 errors · 2 warnings');
    expect(resultHeader(r(0, 1), en: true), 'Parsed · 1 warning');
    expect(resultHeader(r(0, 2), en: true), 'Parsed · 2 warnings');
  });
}
