# Pamięć projektu

- [2026-11-09] [preferencja] Po skończeniu każdego zadania, zaraz po commicie, ZAWSZE uruchomić `npm run install:app` (bez pytania, w tle, bo build Tauri trwa kilka minut). Skrypt buduje HEAD, więc najpierw commit. Zatrzymuje działającą instancję i podmienia apkę w `/Applications`.
- [2026-11-12] [projekt] Tauri nie ma WebDrivera na macOS, więc okna nie testuje nic: frontend sprawdza `npm run test:e2e` (Playwright, headless Chromium, backend z `src/dev-mock.ts` pod `window.mockBackend`, port 1431), backend `cargo test`. Natywny dialog Uninstall i przeniesienie do Kosza sprawdza się ręcznie w zainstalowanej apce.
- [2026-11-12] [projekt] `GIT_EVENTS_MONITOR_DATA_DIR` (ścieżka bezwzględna) przenosi `settings.json` i `state.json` do innego katalogu; taki przebieg jest izolowany (Data i Uninstall widzą tylko bundle i ten katalog, autostart i preferencje prawdziwej instalacji zostają).
- [2026-11-12] [projekt] Audyt `desktop-standards` zgłasza ❌ "Wersja w topbarze" fałszywie: element `.topbar-version` powstaje przez `el("span", "topbar-version")` w `src/topbar.ts`, a skrypt szuka literalnego `class="…version"`.
- [2026-11-12] [projekt] Screenshoty README (poza `hero.png`, które jest kompozycją bez harnessu) to zrzuty Playwrighta z dev mocka: viewport 540x560, `deviceScaleFactor: 2`, ustawienia przewinięte na dół.
