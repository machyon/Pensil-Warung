import 'package:flutter/services.dart';
import 'package:google_fonts/google_fonts.dart';
import 'package:material_ui/material_ui.dart';

/// Colour tokens. `light` and `dark` are the two palettes; screens read `context.colors.<token>`.
/// New tokens are APPENDED to every list below (field, constructor, copyWith, lerp, light, dark).
@immutable
class AppColors extends ThemeExtension<AppColors> {
  const AppColors({
    required this.ink,
    required this.paper,
    required this.surface,
    required this.border,
    required this.fieldBorder,
    required this.muted,
    required this.label,
    required this.faint,
    required this.chip,
    required this.disabled,
    required this.onDisabled,
    required this.avatar,
    required this.accent,
    required this.onAccent,
    required this.error,
    required this.errorBg,
    required this.danger,
    required this.track,
    required this.shadow,
    required this.onDanger,
    required this.onAvatar,
    required this.accentGlow,
    required this.trendBar,
    required this.segment1,
    required this.segment2,
    required this.segment3,
    required this.segment4,
    required this.segment5,
    required this.segment6,
  });

  final Color ink;
  final Color paper;
  final Color surface;
  final Color border;
  final Color fieldBorder;
  final Color muted;
  final Color label;
  final Color faint;
  final Color chip;
  final Color disabled;
  final Color onDisabled;
  final Color avatar;
  final Color accent;
  final Color onAccent;
  final Color error;
  final Color errorBg;
  final Color danger;
  final Color track;
  final Color shadow;
  final Color onDanger;
  final Color onAvatar;
  final Color accentGlow;
  final Color trendBar;
  final Color segment1;
  final Color segment2;
  final Color segment3;
  final Color segment4;
  final Color segment5;
  final Color segment6;

  static const light = AppColors(
    ink: Color(0xFF1B1B19),
    paper: Color(0xFFF3F2F1),
    surface: Color(0xFFFFFFFF),
    border: Color(0xFFE3E3E1),
    fieldBorder: Color(0xFFD1D1D0),
    muted: Color(0xFF626260),
    label: Color(0xFF4F4F4D),
    faint: Color(0xFF8C8B89),
    chip: Color(0xFFEAE9E8),
    disabled: Color(0xFFDEDEDD),
    onDisabled: Color(0xFF7C7B79),
    avatar: Color(0xFF3A3A38),
    accent: Color(0xFFFFC727),
    onAccent: Color(0xFF2A2000),
    error: Color(0xFFB63325),
    errorBg: Color(0xFFF6E7E5),
    danger: Color(0xFFB3261E),
    track: Color(0xFFDEDEDD),
    shadow: Color(0x1F000000),
    onDanger: Color(0xFFFFFFFF),
    onAvatar: Color(0xFFFFFFFF),
    accentGlow: Color(0x59FFC727),
    trendBar: Color(0xFFAA8417),
    segment1: Color(0xFFFF3B30),
    segment2: Color(0xFFFFCC00),
    segment3: Color(0xFF007AFF),
    segment4: Color(0xFFFF9500),
    segment5: Color(0xFFAF52DE),
    segment6: Color(0xFFC7C7CC),
  );

  static const dark = AppColors(
    ink: Color(0xFFEAE9E7),
    paper: Color(0xFF11100F),
    surface: Color(0xFF1C1C1A),
    border: Color(0xFF2E2E2C),
    fieldBorder: Color(0xFF484846),
    muted: Color(0xFFADACA9),
    label: Color(0xFFCDCCCA),
    faint: Color(0xFF757472),
    chip: Color(0xFF262524),
    disabled: Color(0xFF31302F),
    onDisabled: Color(0xFF696966),
    avatar: Color(0xFF4D4D4B),
    accent: Color(0xFFEEC14E),
    onAccent: Color(0xFF2A2000),
    error: Color(0xFFFF453A),
    errorBg: Color(0xFF422E29),
    danger: Color(0xFFFF453A),
    track: Color(0xFF31302F),
    shadow: Color(0x66000000),
    onDanger: Color(0xFF11100F),
    onAvatar: Color(0xFFEAE9E7),
    accentGlow: Color(0x29EEC14E),
    trendBar: Color(0xFFA0812F),
    segment1: Color(0xFFFF453A),
    segment2: Color(0xFFFFD60A),
    segment3: Color(0xFF0A84FF),
    segment4: Color(0xFFFF9F0A),
    segment5: Color(0xFFBF5AF2),
    segment6: Color(0xFF636366),
  );

  @override
  AppColors copyWith({
    Color? ink,
    Color? paper,
    Color? surface,
    Color? border,
    Color? fieldBorder,
    Color? muted,
    Color? label,
    Color? faint,
    Color? chip,
    Color? disabled,
    Color? onDisabled,
    Color? avatar,
    Color? accent,
    Color? onAccent,
    Color? error,
    Color? errorBg,
    Color? danger,
    Color? track,
    Color? shadow,
    Color? onDanger,
    Color? onAvatar,
    Color? accentGlow,
    Color? trendBar,
    Color? segment1,
    Color? segment2,
    Color? segment3,
    Color? segment4,
    Color? segment5,
    Color? segment6,
  }) =>
      AppColors(
        ink: ink ?? this.ink,
        paper: paper ?? this.paper,
        surface: surface ?? this.surface,
        border: border ?? this.border,
        fieldBorder: fieldBorder ?? this.fieldBorder,
        muted: muted ?? this.muted,
        label: label ?? this.label,
        faint: faint ?? this.faint,
        chip: chip ?? this.chip,
        disabled: disabled ?? this.disabled,
        onDisabled: onDisabled ?? this.onDisabled,
        avatar: avatar ?? this.avatar,
        accent: accent ?? this.accent,
        onAccent: onAccent ?? this.onAccent,
        error: error ?? this.error,
        errorBg: errorBg ?? this.errorBg,
        danger: danger ?? this.danger,
        track: track ?? this.track,
        shadow: shadow ?? this.shadow,
        onDanger: onDanger ?? this.onDanger,
        onAvatar: onAvatar ?? this.onAvatar,
        accentGlow: accentGlow ?? this.accentGlow,
        trendBar: trendBar ?? this.trendBar,
        segment1: segment1 ?? this.segment1,
        segment2: segment2 ?? this.segment2,
        segment3: segment3 ?? this.segment3,
        segment4: segment4 ?? this.segment4,
        segment5: segment5 ?? this.segment5,
        segment6: segment6 ?? this.segment6,
      );

  @override
  AppColors lerp(AppColors? other, double t) {
    if (other == null) return this;
    return AppColors(
      ink: Color.lerp(ink, other.ink, t)!,
      paper: Color.lerp(paper, other.paper, t)!,
      surface: Color.lerp(surface, other.surface, t)!,
      border: Color.lerp(border, other.border, t)!,
      fieldBorder: Color.lerp(fieldBorder, other.fieldBorder, t)!,
      muted: Color.lerp(muted, other.muted, t)!,
      label: Color.lerp(label, other.label, t)!,
      faint: Color.lerp(faint, other.faint, t)!,
      chip: Color.lerp(chip, other.chip, t)!,
      disabled: Color.lerp(disabled, other.disabled, t)!,
      onDisabled: Color.lerp(onDisabled, other.onDisabled, t)!,
      avatar: Color.lerp(avatar, other.avatar, t)!,
      accent: Color.lerp(accent, other.accent, t)!,
      onAccent: Color.lerp(onAccent, other.onAccent, t)!,
      error: Color.lerp(error, other.error, t)!,
      errorBg: Color.lerp(errorBg, other.errorBg, t)!,
      danger: Color.lerp(danger, other.danger, t)!,
      track: Color.lerp(track, other.track, t)!,
      shadow: Color.lerp(shadow, other.shadow, t)!,
      onDanger: Color.lerp(onDanger, other.onDanger, t)!,
      onAvatar: Color.lerp(onAvatar, other.onAvatar, t)!,
      accentGlow: Color.lerp(accentGlow, other.accentGlow, t)!,
      trendBar: Color.lerp(trendBar, other.trendBar, t)!,
      segment1: Color.lerp(segment1, other.segment1, t)!,
      segment2: Color.lerp(segment2, other.segment2, t)!,
      segment3: Color.lerp(segment3, other.segment3, t)!,
      segment4: Color.lerp(segment4, other.segment4, t)!,
      segment5: Color.lerp(segment5, other.segment5, t)!,
      segment6: Color.lerp(segment6, other.segment6, t)!,
    );
  }
}

extension AppColorsContext on BuildContext {
  AppColors get colors => Theme.of(this).extension<AppColors>() ?? AppColors.light; // bare MaterialApp (tests) is light
}

/// [color] null inherits the theme's text colour.
TextStyle appText(double size, {FontWeight weight = FontWeight.w500, Color? color, double? letterSpacing}) =>
    GoogleFonts.plusJakartaSans(fontSize: size, fontWeight: weight, color: color, letterSpacing: letterSpacing);

TextStyle monoText(double size, {Color? color}) => GoogleFonts.robotoMono(fontSize: size, color: color);

ThemeData buildTheme(Brightness brightness) {
  final c = brightness == Brightness.dark ? AppColors.dark : AppColors.light;
  final base = ThemeData(
    useMaterial3: true,
    colorScheme: ColorScheme.fromSeed(seedColor: AppColors.light.accent, brightness: brightness).copyWith(
      primary: c.accent,
      onPrimary: c.onAccent,
      surface: c.surface,
      onSurface: c.ink,
      error: c.error,
    ),
    scaffoldBackgroundColor: c.paper,
    extensions: [c],
  );
  return base.copyWith(
    textTheme: GoogleFonts.plusJakartaSansTextTheme(base.textTheme).apply(bodyColor: c.ink, displayColor: c.ink),
    dividerColor: c.border,
    appBarTheme: AppBarTheme(
      systemOverlayStyle: brightness == Brightness.dark ? SystemUiOverlayStyle.light : SystemUiOverlayStyle.dark,
    ),
  );
}
