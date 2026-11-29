import 'package:material_ui/material_ui.dart';

import '../theme.dart';

enum _Kind { primary, secondary, danger }

class _AppButton extends StatelessWidget {
  const _AppButton({
    super.key,
    required this.label,
    required this.onPressed,
    required this.kind,
    this.busy = false,
  });

  final String label;
  final VoidCallback? onPressed;
  final _Kind kind;
  final bool busy;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null && !busy;
    final c = context.colors;
    final (fill, fg, side) = switch (kind) {
      _Kind.primary => (c.accent, c.onAccent, null),
      _Kind.secondary => (c.surface, c.ink, BorderSide(color: c.fieldBorder)),
      _Kind.danger => (c.danger, c.onDanger, null),
    };
    return SizedBox(
      width: double.infinity,
      height: 56,
      child: Material(
        color: enabled ? fill : context.colors.disabled,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(18),
          side: enabled ? side ?? BorderSide.none : BorderSide.none,
        ),
        child: InkWell(
          borderRadius: BorderRadius.circular(18),
          onTap: enabled ? onPressed : null,
          child: Center(
            child: busy
                ? SizedBox(
                    width: 22,
                    height: 22,
                    child: CircularProgressIndicator(strokeWidth: 2.5, color: context.colors.onDisabled),
                  )
                : Text(label, style: appText(16, weight: FontWeight.w800, color: enabled ? fg : context.colors.onDisabled)),
          ),
        ),
      ),
    );
  }
}

/// Yellow call-to-action. `busy` disables it and shows a spinner (no double send).
class PrimaryButton extends _AppButton {
  const PrimaryButton({super.key, required super.label, required super.onPressed, super.busy}) : super(kind: _Kind.primary);
}

class SecondaryButton extends _AppButton {
  const SecondaryButton({super.key, required super.label, required super.onPressed, super.busy}) : super(kind: _Kind.secondary);
}

/// Destructive confirm (Ya, hapus).
class DangerButton extends _AppButton {
  const DangerButton({super.key, required super.label, required super.onPressed, super.busy}) : super(kind: _Kind.danger);
}
