# Rusty Launcher

Nowoczesny, desktopowy launcher dla Minecrafta, napisany w Pythonie przy użyciu `customtkinter` oraz `minecraft-launcher-lib`.

## Funkcje
- **Czysty interfejs:** Nowoczesny, ciemny motyw.
- **Wieloplatformowość:** Obsługa Vanilla, Fabric i Forge.
- **Automatyzacja:** Automatyczne pobieranie brakujących wersji gry oraz odpowiedniego środowiska Java.
- **Bezpieczeństwo:** Izolacja plików gry w folderze `./minecraft_data`.
- **Tryb Offline:** Generowanie poprawnego UUID dla trybu offline.
- **Wygoda:** Zapis konfiguracji użytkownika, obsługa RAM, panel logów na żywo.

## Instalacja

1. Sklonuj repozytorium:
   ```bash
   git clone <URL_REPO>
   cd rusty_launcher
   ```
2. Stwórz wirtualne środowisko i zainstaluj zależności:
   ```bash
   python -m venv .venv
   .\.venv\Scripts\activate
   pip install -r requirements.txt
   ```
3. Uruchom launcher:
   ```bash
   python main.py
   ```

## Wymagania
- Python 3.10+
- `customtkinter`
- `minecraft-launcher-lib`
