import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'routes/route_observer.dart';
import '../l10n/app_localizations.dart';
import 'report_upload.dart';
import 'screens/device_list_screen.dart';
import 'screens/languages_screen.dart';
import 'screenshot_capture.dart';
import 'widgets/settings_drawer.dart';

String _shellTitle(BuildContext context, GoRouterState state) {
  switch (state.uri.path) {
    case Routes.home:
      return AppLocalizations.of(context)!.selectInput;
    case Routes.languages:
      return AppLocalizations.of(context)!.languages;
  }
  return 'Groovebox';
}

bool _uploadPromptShown = false;

void _scheduleUploadPrompt(BuildContext context) {
  if (_uploadPromptShown) return;
  _uploadPromptShown = true;
  WidgetsBinding.instance.addPostFrameCallback((_) {
    flushPendingReports(context);
  });
}

Widget _scaffold(BuildContext context, GoRouterState state, Widget child) {
  _scheduleUploadPrompt(context);
  final scaffold = state.uri.path == Routes.languages
      ? Scaffold(
          appBar: AppBar(
            leading: IconButton(
              icon: const Icon(Icons.arrow_back),
              onPressed: () => GoRouter.of(context).pop(),
            ),
            title: Text(_shellTitle(context, state)),
          ),
          body: child,
        )
      : Scaffold(
          appBar: AppBar(title: Text(_shellTitle(context, state))),
          drawer: SettingsDrawer(hasSmallHeader: false),
          body: child,
        );

  return RepaintBoundary(key: FeedbackScreenCapture.rootKey, child: scaffold);
}

class Routes {
  static const String home = "/home";
  static const String languages = "/languages";
}

final router = GoRouter(
  initialLocation: Routes.home,
  observers: [routeObserver],
  routes: [
    ShellRoute(
      builder: (context, state, child) {
        return _scaffold(context, state, child);
      },
      routes: [
        GoRoute(
          path: Routes.home,
          builder: (context, state) => const HomeScreen(),
        ),
        GoRoute(
          path: Routes.languages,
          builder: (context, state) => const LanguageSelectionScreen(),
        ),
      ],
    ),
  ],
);
