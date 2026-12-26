# Rusty Launcher

Nowoczesny, desktopowy launcher dla Minecrafta, napisany w Pythonie przy użyciu `customtkinter` oraz `minecraft-launcher-lib`.

## Funkcje
- **Czysty interfejs:** Nowoczesny, ciemny motyw (customtkinter).
- **Wieloplatformowość:** Obsługa Vanilla, Fabric i Forge.
- **Automatyzacja:** Automatyczne pobieranie brakujących wersji gry oraz odpowiedniego środowiska Java (Java 8/17/21 dobierana automatycznie do wersji Minecrafta).
- **Pobieranie modów z launchera:** Przeglądarka Modrinth — wyszukiwanie modów, resource packów i shaderów, filtrowane po wybranej wersji i loaderze, z automatyczną instalacją do folderu `mods`.
- **Bezpieczeństwo:** Izolacja plików gry w folderze `./minecraft_data`.
- **Tryb Offline:** Generowanie poprawnego UUID dla trybu offline (zgodnego z serwerami offline-mode).
- **Wygoda:** Zapis konfiguracji użytkownika (`config.json`), suwak RAM, pasek postępu instalacji, panel logów na żywo z logami gry i błędów crasha.

## Instalacja

1. Sklonuj repozytorium:
   ```bash
   git clone https://github.com/plmiaww/mc-launcher-python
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
