import 'package:material_ui/material_ui.dart';

import '../../../data/api_exception.dart';
import 'empty_state.dart';
import '../../../data/api_error_text.dart';
import '../l10n.dart';

/// Network error ([30] layout) or the server message (English by error code), with "Coba lagi".
class ErrorView extends StatelessWidget {
  const ErrorView({super.key, required this.error, required this.onRetry});

  final Object error;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final e = error;
    if (e is ApiException) {
      return EmptyState(
        icon: Icons.error_outline,
        title: context.tr('Terjadi masalah', 'Something went wrong'),
        text: errorText(e, en: context.isEn),
        actionLabel: context.tr('Coba lagi', 'Try again'),
        onAction: onRetry,
      );
    }
    return EmptyState(
      icon: Icons.wifi_off_rounded,
      title: context.tr('Tidak ada koneksi', 'No connection'),
      text: context.tr('Periksa internet kamu, lalu coba lagi.', 'Check your internet, then try again.'),
      actionLabel: context.tr('Coba lagi', 'Try again'),
      onAction: onRetry,
    );
  }
}
