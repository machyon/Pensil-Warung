import 'package:flutter/services.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import 'package:shared_preferences/shared_preferences.dart';

import 'config.dart';
import 'data/api_client.dart';
import 'data/prefs.dart';
import 'data/repositories/account_repository.dart';
import 'data/repositories/auth_repository.dart';
import 'data/repositories/broadcast_repository.dart';
import 'data/repositories/broadcaster_repository.dart';
import 'data/repositories/catat_repository.dart';
import 'ui/broadcaster/broadcast_draft.dart';
import 'ui/broadcaster/siaran_view_model.dart';
import 'ui/catat/catat_view_model.dart';
import 'data/repositories/analytics_repository.dart';
import 'data/repositories/product_repository.dart';
import 'data/repositories/transaction_repository.dart';
import 'data/session.dart';
import 'routing/router.dart';
import 'ui/core/l10n.dart';
import 'ui/core/theme.dart';
import 'ui/notifications/notification_feed.dart';
import 'ui/settings/display_settings.dart';
import 'ui/settings/google_reauth.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  try {
    checkConfig();
  } on StateError catch (e) {
    // Throwing before runApp leaves the OS launch splash (app icon) up forever.
    runApp(MaterialApp(
      home: Scaffold(
        body: Center(
          child: Padding(padding: const EdgeInsets.all(24), child: Text(e.message, textAlign: TextAlign.center)),
        ),
      ),
    ));
    return;
  }
  await Future.wait([initializeDateFormatting('id'), initializeDateFormatting('en')]);
  final prefs = Prefs(await SharedPreferences.getInstance());
  final session = Session();
  final api = ApiClient(token: () => session.token, onUnauthorized: session.signOut);
  runApp(MyApp(session: session, api: api, prefs: prefs));
}

class MyApp extends StatefulWidget {
  const MyApp({super.key, required this.session, required this.api, required this.prefs});

  final Session session;
  final ApiClient api;
  final Prefs prefs;

  @override
  State<MyApp> createState() => _MyAppState();
}

class _MyAppState extends State<MyApp> with WidgetsBindingObserver {
  late final _display = DisplaySettings(widget.prefs);
  late bool _wasEnglish = appEnglish;

  void _onDisplay() {
    if (appEnglish == _wasEnglish) return;
    _wasEnglish = appEnglish;
    rebuildAll();
  }

  late final _router = buildRouter(widget.session);
  late final _products = ProductRepository(widget.api);
  late final _transactions = TransactionRepository(widget.api, _products);
  late final _feed = NotificationFeed(BroadcastRepository(widget.api), widget.prefs);
  late final _siaran = SiaranViewModel(BroadcasterRepository(widget.api));
  late final _draft = BroadcastDraft(BroadcasterRepository(widget.api), _siaran);
  late final _catat = CatatViewModel(CatatRepository(widget.api, _products), _products, _transactions);

  void _onSession() {
    if (!widget.session.signedIn) {
      _products.clear();
      _catat.clear();
      _feed.clear();
      _siaran.clear();
      _draft.reset();
    } else if (!_feed.loaded) {
      _feed.load();
    }
    if (widget.session.user?.isBroadcaster ?? false) {
      if (!_siaran.loaded) _siaran.load();
    }
  }

  @override
  void didChangeLocales(List<Locale>? locales) => _display.refresh(); // Ikuti HP

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed && widget.session.signedIn) _feed.load();
  }

  @override
  void initState() {
    super.initState();
    widget.session.addListener(_onSession);
    _display.addListener(_onDisplay);
    WidgetsBinding.instance.addObserver(this);
    if (widget.session.signedIn) _feed.load();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    widget.session.removeListener(_onSession);
    _feed.dispose();
    _siaran.dispose();
    _draft.dispose();
    _display.removeListener(_onDisplay);
    _display.dispose();
    _catat.dispose();
    _router.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MultiProvider(
      providers: [
        ChangeNotifierProvider.value(value: widget.session),
        Provider.value(value: widget.api),
        Provider(create: (_) => AuthRepository(widget.api)),
        Provider(create: (_) => AccountRepository(widget.api)),
        Provider(create: (_) => const GoogleReauth()),
        ChangeNotifierProvider.value(value: _products),
        ChangeNotifierProvider.value(value: _transactions),
        Provider(create: (_) => AnalyticsRepository(widget.api)),
        ChangeNotifierProvider.value(value: _catat),
        ChangeNotifierProvider.value(value: _feed),
        ChangeNotifierProvider.value(value: _siaran),
        ChangeNotifierProvider.value(value: _draft),
        ChangeNotifierProvider.value(value: _display),
        Provider(create: (_) => BroadcasterRepository(widget.api)),
        Provider(create: (_) => CatatRepository(widget.api, _products)),
      ],
      child: ListenableBuilder(
        listenable: _display,
        builder: (context, _) => MaterialApp.router(
          title: 'Pensil Warung',
          theme: buildTheme(Brightness.light),
          darkTheme: buildTheme(Brightness.dark),
          themeMode: _display.themeMode,
          locale: _display.locale,
          supportedLocales: const [Locale('id'), Locale('en')],
          localizationsDelegates: GlobalMaterialLocalizations.delegates,
          routerConfig: _router,
          builder: (context, child) => AnnotatedRegion<SystemUiOverlayStyle>(
            value: (Theme.of(context).brightness == Brightness.dark ? SystemUiOverlayStyle.light : SystemUiOverlayStyle.dark)
                .copyWith(statusBarColor: Colors.transparent, systemNavigationBarColor: context.colors.paper),
            child: MediaQuery(
              data: MediaQuery.of(context).copyWith(textScaler: _display.textScaler),
              child: child!,
            ),
          ),
        ),
      ),
    );
  }
}
