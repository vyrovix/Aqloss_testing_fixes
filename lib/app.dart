import 'dart:async';
import 'dart:io';
import 'package:aqloss/plugins/plugin_api.dart';
import 'package:aqloss/plugins/plugin_registry.dart';
import 'package:aqloss/services/file_open_service.dart';
import 'package:aqloss/services/audio_service.dart';
import 'package:aqloss/services/linux_window_service.dart';
import 'package:aqloss/theme/material3_theme.dart';
import 'package:aqloss/theme/standalone_theme.dart';
import 'package:aqloss/theme/ui_framework.dart';
import 'package:aqloss/util/reduce_motion.dart';
import 'package:aqloss/l10n/l10n.dart';
import 'package:flutter/material.dart' hide ThemeMode;
import 'package:flutter/material.dart' as theme;
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:aqloss/providers/settings_provider.dart';
import 'package:aqloss/providers/accent_provider.dart';
import 'package:aqloss/providers/player_provider.dart';
import 'package:aqloss/providers/window_chrome_provider.dart';
import 'package:aqloss/widgets/settings_watcher.dart';
import 'package:aqloss/widgets/mini_player_window.dart';
import 'screens/home_screen.dart';

bool get _isLinux => Platform.isLinux;

class AqlossApp extends ConsumerStatefulWidget {
  const AqlossApp({super.key});

  @override
  ConsumerState<AqlossApp> createState() => _AqlossAppState();
}

class _AqlossAppState extends ConsumerState<AqlossApp>
    with WidgetsBindingObserver {
  bool _isMaximize = false;
  bool _closing = false;

  void _onMaximizedChanged() {
    if (!mounted) return;
    setState(() => _isMaximize = LinuxWindowService.maximized.value);
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    LinuxWindowService.onCloseRequested = _handleWindowClose;
    LinuxWindowService.onFocus = () {
      PluginRegistry.instance.dispatchAppForeground(const AppForegroundEvent());
    };
    LinuxWindowService.maximized.addListener(_onMaximizedChanged);
    _isMaximize = LinuxWindowService.maximized.value;
    if (_isLinux) {
      bindWindowChromeChannel((flush) {
        if (!mounted) return;
        if (ref.read(windowFlushProvider) == flush) return;
        ref.read(windowFlushProvider.notifier).state = flush;
      });
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    LinuxWindowService.maximized.removeListener(_onMaximizedChanged);
    LinuxWindowService.onCloseRequested = null;
    LinuxWindowService.onFocus = null;
    super.dispose();
  }

  @override
  void didChangeLocales(List<Locale>? locales) {
    setState(() {});
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      PluginRegistry.instance.dispatchAppForeground(const AppForegroundEvent());
    } else if (state == AppLifecycleState.hidden ||
        state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      ref.read(playerProvider.notifier).persistPlayback();
    }
  }

  Future<void> _handleWindowClose() async {
    if (_closing) return;
    _closing = true;
    await ref.read(playerProvider.notifier).persistPlayback();
    await AudioService.shutdown();
    await LinuxWindowService.allowClose();
  }

  @override
  Widget build(BuildContext context) {
    final settings = ref.watch(settingsProvider);
    final catalog =
        ref.watch(l10nCatalogProvider).asData?.value ?? L10nCatalog.empty;
    final language = resolveLanguage(
      preference: settings.language,
      systemCode: View.of(context).platformDispatcher.locale.languageCode,
      available: catalog.codes,
    );
    final english = catalog.tableFor('en');
    AppCopy.apply(
      catalog.tableFor(language),
      english: english.isEmpty ? null : english,
    );
    final navKey = FileOpenService.instance.navigatorKey;

    final linuxFlush =
        _isLinux && (ref.watch(windowFlushProvider) || _isMaximize);
    final isWindowedLinux = _isLinux && !linuxFlush;

    Color? accent;
    if (settings.accentMode != AccentMode.off) {
      accent = ref.watch(accentColorProvider);
    }

    return _AqlossMaterialApp(
      settings: settings,
      accent: accent,
      navKey: navKey,
      isWindowedLinux: isWindowedLinux,
      language: language,
    );
  }
}

class _AqlossMaterialApp extends StatelessWidget {
  final SettingsState settings;
  final Color? accent;
  final GlobalKey<NavigatorState> navKey;
  final bool isWindowedLinux;
  final String language;

  const _AqlossMaterialApp({
    required this.settings,
    required this.accent,
    required this.navKey,
    required this.isWindowedLinux,
    required this.language,
  });

  @override
  Widget build(BuildContext context) {
    final materialThemeMode = switch (settings.themeMode) {
      ThemeMode.dark => theme.ThemeMode.dark,
      ThemeMode.light => theme.ThemeMode.light,
      ThemeMode.system => theme.ThemeMode.system,
    };

    final useM3 = settings.uiFramework == UiFramework.material3;
    final compactDesktop = useM3;

    final lightTheme = useM3
        ? buildMaterial3Theme(
            brightness: Brightness.light,
            dynamicScheme: null,
            accent: accent,
            compactDesktop: compactDesktop,
          )
        : buildStandaloneTheme(brightness: Brightness.light, accent: accent);

    final darkTheme = useM3
        ? buildMaterial3Theme(
            brightness: Brightness.dark,
            dynamicScheme: null,
            accent: accent,
            compactDesktop: compactDesktop,
          )
        : buildStandaloneTheme(brightness: Brightness.dark, accent: accent);

    return MaterialApp(
      color: Colors.transparent,
      title: 'Aqloss',
      debugShowCheckedModeBanner: false,
      locale: _materialLocale(language),
      localizationsDelegates: const [
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      themeMode: materialThemeMode,
      theme: lightTheme,
      darkTheme: darkTheme,
      navigatorKey: navKey,
      builder: (context, child) {
        final reduce = combineReduceMotion(
          setting: settings.reduceMotion,
          system: MediaQuery.disableAnimationsOf(context),
        );
        Widget content = child ?? const SizedBox.shrink();
        if (reduce) {
          content = MediaQuery(
            data: MediaQuery.of(context).copyWith(disableAnimations: true),
            child: Theme(
              data: reduceMotionTheme(Theme.of(context)),
              child: content,
            ),
          );
        }

        final radius = isWindowedLinux
            ? BorderRadius.circular(14.0)
            : BorderRadius.zero;

        if (isWindowedLinux) {
          return Container(
            padding: const EdgeInsets.all(14.0),
            color: Colors.transparent,
            child: Container(
              decoration: BoxDecoration(
                borderRadius: radius,
                boxShadow: [
                  BoxShadow(
                    color: Colors.black.withValues(alpha: 0.4),
                    blurRadius: 14.0,
                    spreadRadius: 1.0,
                  ),
                ],
              ),
              child: ClipRRect(
                borderRadius: radius,
                child: Material(color: Colors.transparent, child: content),
              ),
            ),
          );
        }

        return ClipRRect(
          borderRadius: radius,
          child: Material(color: Colors.transparent, child: content),
        );
      },
      home: const MiniPlayerOverlay(
        child: SettingsWatcher(child: HomeScreen()),
      ),
    );
  }
}

Locale _materialLocale(String language) {
  final supported =
      kMaterialSupportedLanguages.contains(language) &&
      kCupertinoSupportedLanguages.contains(language) &&
      kWidgetsSupportedLanguages.contains(language);
  if (supported) return Locale(language);
  return const Locale('en');
}
