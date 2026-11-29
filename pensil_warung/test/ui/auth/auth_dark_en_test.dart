import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pensil_warung/data/api_client.dart';
import 'package:pensil_warung/data/repositories/auth_repository.dart';
import 'package:pensil_warung/data/session.dart';
import 'package:pensil_warung/ui/auth/login_screen.dart';
import 'package:pensil_warung/ui/core/l10n.dart';
import 'package:pensil_warung/ui/core/theme.dart';
import 'package:pensil_warung/ui/core/widgets/buttons.dart';
import 'package:pensil_warung/ui/landing/landing_screen.dart';
import 'package:provider/provider.dart';

void main() {
  setUp(() => appEnglish = true);
  tearDown(() => appEnglish = false);

  Widget app(Widget home, http.Response Function() reply) => MultiProvider(
    providers: [
      ChangeNotifierProvider(create: (_) => Session()),
      Provider(create: (_) => AuthRepository(ApiClient(baseUrl: 'http://x', client: MockClient((_) async => reply())))),
    ],
    child: MaterialApp(theme: buildTheme(Brightness.dark), locale: const Locale('en'), home: home),
  );

  testWidgets('landing: dark + English', (tester) async {
    await tester.pumpWidget(app(const LandingScreen(), () => http.Response('{}', 200)));
    expect(find.text('Log sales as easily as writing in a notebook'), findsOneWidget);
    expect(find.text('Get started'), findsOneWidget);
    expect(find.text('I already have an account'), findsOneWidget);
  });

  testWidgets('login: dark + English, wrong password text', (tester) async {
    FlutterSecureStorage.setMockInitialValues({});
    final body = '{"error":{"code":"invalid_credentials","message":"Salah."}}';
    await tester.pumpWidget(
      app(const LoginScreen(), () => http.Response(body, 401, headers: {'content-type': 'application/json'})),
    );
    expect(find.text('Continue your sales log.'), findsOneWidget);
    expect(find.text('Log in with Google'), findsOneWidget);
    await tester.enterText(find.byType(TextField).at(0), 'a@b.c');
    await tester.enterText(find.byType(TextField).at(1), 'salahsalah');
    await tester.tap(find.byType(PrimaryButton));
    await tester.pumpAndSettle();
    expect(find.text('Wrong email or password'), findsOneWidget);
  });
}
