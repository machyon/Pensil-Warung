import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n.dart';
import '../theme.dart';

class LabeledField extends StatefulWidget {
  const LabeledField({
    super.key,
    required this.label,
    this.controller,
    this.hint,
    this.helper,
    this.error,
    this.password = false,
    this.keyboardType,
    this.onChanged,
    this.textInputAction,
    this.autofocus = false,
    this.prefix,
    this.inputFormatters,
  });

  final String label;
  final TextEditingController? controller;
  final String? hint;
  final String? helper;
  final String? error;
  final bool password;
  final TextInputType? keyboardType;
  final ValueChanged<String>? onChanged;
  final TextInputAction? textInputAction;
  final bool autofocus;

  /// Fixed text before the input, such as `Rp`.
  final String? prefix;
  final List<TextInputFormatter>? inputFormatters;

  @override
  State<LabeledField> createState() => _LabeledFieldState();
}

class _LabeledFieldState extends State<LabeledField> {
  bool _hidden = true;

  OutlineInputBorder _border(Color c, [double w = 1]) => OutlineInputBorder(
        borderRadius: BorderRadius.circular(16),
        borderSide: BorderSide(color: c, width: w),
      );

  @override
  Widget build(BuildContext context) {
    final hasError = widget.error != null;
    final note = widget.error ?? widget.helper;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(widget.label, style: appText(14, weight: FontWeight.w700, color: context.colors.label)),
        const SizedBox(height: 6),
        SizedBox(
          height: 56,
          child: TextField(
            controller: widget.controller,
            autofocus: widget.autofocus,
            obscureText: widget.password && _hidden,
            keyboardType: widget.keyboardType,
            textInputAction: widget.textInputAction,
            onChanged: widget.onChanged,
            inputFormatters: widget.inputFormatters,
            style: appText(16),
            decoration: InputDecoration(
              hintText: widget.hint,
              prefixIcon: widget.prefix == null
                  ? null
                  : Padding(
                      padding: const EdgeInsets.only(left: 16, right: 6),
                      child: Center(
                        widthFactor: 1,
                        child: Text(widget.prefix!, style: appText(15, weight: FontWeight.w600, color: context.colors.muted)),
                      ),
                    ),
              hintStyle: appText(16, color: context.colors.faint),
              filled: true,
              fillColor: context.colors.surface,
              contentPadding: const EdgeInsets.symmetric(horizontal: 16),
              enabledBorder: hasError ? _border(context.colors.error, 2) : _border(context.colors.fieldBorder),
              focusedBorder: _border(hasError ? context.colors.error : context.colors.ink, 2),
              suffixIcon: widget.password
                  ? IconButton(
                      tooltip: _hidden ? context.tr('Tampilkan kata sandi', 'Show password') : context.tr('Sembunyikan kata sandi', 'Hide password'),
                      icon: Icon(_hidden ? Icons.visibility_outlined : Icons.visibility_off_outlined,
                          color: context.colors.muted),
                      onPressed: () => setState(() => _hidden = !_hidden),
                    )
                  : null,
            ),
          ),
        ),
        if (note != null)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: Text(note,
                style: hasError
                    ? appText(14, weight: FontWeight.w700, color: context.colors.error)
                    : appText(13, color: context.colors.muted)),
          ),
      ],
    );
  }
}
