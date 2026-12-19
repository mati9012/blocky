<p align="center"><img src="assets/icon-256.png" width="112" alt="Logo Blocky"></p>

<h1 align="center">Blocky</h1>

<p align="center"><b>Serwery Minecraft, po prostu.</b><br>
Twórz, uruchamiaj i zarządzaj serwerami Minecraft na Windows, macOS i Linux: z aplikacji desktop, panelu web albo wiersza poleceń.</p>

<p align="center">
<a href="https://github.com/mati9012/blocky/releases/latest">Pobierz</a> ·
<a href="https://mati9012.github.io/blocky/pl/">Dokumentacja</a> ·
<a href="README.md">English</a>
</p>

![Panel web Blocky](docs/screenshots/web-overview.jpg)

## Co to jest

Blocky to jeden rdzeń w Rust i trzy sposoby obsługi:

- **`blocky`**: narzędzie wiersza poleceń, które robi wszystko, łącznie z uruchomieniem panelu web.
- **`blocky-server`**: panel web do postawienia na domowym PC albo VPS, z użytkownikami, rolami i logowaniem dwuskładnikowym.
- **`blocky-desktop`**: natywna aplikacja desktop z dwoma wyglądami, Nest (domyślny) i Bento.

Wszystkie trzy korzystają z tego samego folderu danych (`~/.blocky`), więc serwer utworzony w jednym widać w pozostałych. Nie potrzebujesz SSH, SFTP ani Dockera.

## Funkcje

- **Serwery**: Paper, Purpur, Vanilla, Fabric, Forge i NeoForge, w każdej wersji udostępnianej przez dostawcę. Blocky pobiera plik serwera i dobiera Javę wymaganą przez daną wersję Minecrafta.
- **Konsola na żywo**: start, stop, restart, wysyłanie komend i logi w czasie rzeczywistym.
- **Pluginy i mody z Modrinth**: kafelki z ikonami, wyszukiwanie na żywo i strony. Blocky instaluje wersję pasującą do serwera razem z jej zależnościami i sprawdza aktualizacje.
- **Pliki**: przeglądanie, edycja plików tekstowych, wgrywanie przeciągnięciem, pobieranie, zmiana nazwy, przenoszenie, kopiowanie i usuwanie.
- **Kopie zapasowe**: kopia zip i przywracanie jednym kliknięciem oraz automatyczne kopie działającego serwera co kilka godzin. Zostają tylko najnowsze.
- **Ustawienia**: edycja `server.properties` w formularzu.
- **Gracze**: lista graczy online.
- **Sieć**: adresy, pod którymi łączą się gracze (lokalny, LAN, publiczny), i zmiana portu.
- **Statystyki**: wykresy CPU, pamięci i graczy z 1 h, 24 h i 7 dni oraz wolna pamięć i dysk.
- **Aktywność**: dziennik tego, kto co zrobił, z powiadomieniami.
- **Panel web**: użytkownicy z rolami admin, operator i viewer, logowanie dwuskładnikowe TOTP, HTTPS, działanie za nginx.
- **Zdalnie**: aplikacja desktop może też zarządzać serwerami w panelu Blocky uruchomionym na innym komputerze.
- **Aktualizacje**: `blocky update` instaluje najnowsze wydanie po sprawdzeniu sumy SHA-256.

## Zrzuty ekranu

| Strona główna | Konsola |
|---|---|
| ![Strona główna](docs/screenshots/web-home.jpg) | ![Konsola](docs/screenshots/web-console.jpg) |
| **Pluginy z Modrinth** | **Pliki** |
| ![Pluginy](docs/screenshots/web-plugins.jpg) | ![Pliki](docs/screenshots/web-files.jpg) |
| **Kopie zapasowe** | **Aplikacja desktop** |
| ![Kopie](docs/screenshots/web-backups.jpg) | ![Desktop](docs/screenshots/desktop-home.jpg) |

## Wymagania

- **Java** do uruchamiania Minecrafta:
  - Java 21 dla 1.20.5–1.21.x,
  - Java 17 dla 1.18–1.20.4,
  - Java 25 dla 26.x i nowszych.

  Blocky ostrzeże, gdy znaleziona Java jest za stara. Instalacja:
  - macOS: `brew install openjdk@21`
  - Debian/Ubuntu: `sudo apt install openjdk-21-jre-headless`
  - Windows: [Adoptium Temurin 21](https://adoptium.net/)
- **Gotowe binarki**: Linux x86_64 i ARM64, macOS na Apple Silicon, Windows x86_64.

## Instalacja

### Linux i macOS jedną linijką

```bash
curl -fsSL https://raw.githubusercontent.com/mati9012/blocky/main/install.sh | sh
```

Skrypt pobiera `blocky` dla Twojego systemu i sprawdza go z plikiem `SHA256SUMS` z wydania. Instaluje do `/usr/local/bin`, jeśli masz tam prawo zapisu, a w przeciwnym razie do `~/.local/bin`. Jeśli wolisz najpierw przeczytać skrypt:

```bash
curl -fsSL https://raw.githubusercontent.com/mati9012/blocky/main/install.sh -o install.sh
less install.sh
sh install.sh
```

### Aplikacja desktop

Pobierz z [najnowszego wydania](https://github.com/mati9012/blocky/releases/latest):

| System | Plik |
|---|---|
| macOS (Apple Silicon) | `Blocky-macos-aarch64.app.zip`: rozpakuj i przenieś `Blocky.app` do Aplikacji |
| Windows | `blocky-desktop-windows-x86_64.exe` |
| Linux x86_64 / ARM64 | `blocky-desktop-linux-x86_64` / `blocky-desktop-linux-aarch64` |

Wydania nie są jeszcze podpisane certyfikatem Apple Developer ID. Przy pierwszym otwarciu macOS powie, że nie może zweryfikować dewelopera: kliknij Gotowe, otwórz **Ustawienia systemowe → Prywatność i ochrona** i kliknij **Otwórz mimo to**. Możesz też wpisać:

```bash
xattr -dr com.apple.quarantine /Applications/Blocky.app
```

Na Windows w oknie SmartScreen wybierz **Więcej informacji → Uruchom mimo to**.

### Ręczne pobranie

Każde wydanie zawiera dla każdego systemu pliki `blocky-*` (CLI), `blocky-server-*` (sam panel web) i `blocky-desktop-*`, a do tego `SHA256SUMS`. Pobierz plik, sprawdź sumę i nadaj prawo uruchamiania:

```bash
sha256sum --check --ignore-missing SHA256SUMS
chmod +x blocky-linux-x86_64
sudo mv blocky-linux-x86_64 /usr/local/bin/blocky
```

### Ze źródeł

```bash
git clone https://github.com/mati9012/blocky
cd blocky
cargo install --path apps/cli
cargo install --path apps/desktop
```

Potrzebujesz stabilnego Rusta. Na Linuksie aplikacja desktop wymaga też pakietów: `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype6-dev libasound2-dev libssl-dev pkg-config`.

## Szybki start

### Wiersz poleceń

```bash
blocky versions --type paper | head
blocky server create --name survival --type paper --minecraft 1.21.4 --memory 4G --accept-eula
blocky start survival
```

`--accept-eula` oznacza akceptację [EULA Minecrafta](https://aka.ms/MinecraftEULA). `blocky start` podłącza konsolę: wpisujesz komendy, `restart` restartuje serwer, a Ctrl+C go zatrzymuje.

### Panel web

```bash
blocky web
```

Otwórz `http://localhost:8080`. Przy pierwszym uruchomieniu terminal wypisze jednorazowy **kod konfiguracji**. Wpisz go w przeglądarce razem z nazwą użytkownika i hasłem, żeby utworzyć administratora. Ctrl+C zatrzymuje panel i serwery, które uruchomił.

| Opcja | Znaczenie |
|---|---|
| `--host 127.0.0.1` | nasłuchuj tylko na tym komputerze (domyślnie `0.0.0.0`, wszystkie interfejsy) |
| `--port 8080` | port panelu |
| `--cert fullchain.pem --key privkey.pem` | serwuj HTTPS bezpośrednio |
| `--behind-proxy` | ufaj nagłówkom `X-Forwarded-*` od reverse proxy na tym samym komputerze |
| `--java /ścieżka/do/java` | Java, która uruchamia serwery |
| `--home /ścieżka` | folder danych (domyślnie `~/.blocky`) |

### Desktop

Otwórz Blocky i kliknij **New server**. Wybierz typ, wersję i pamięć, zaakceptuj EULA i kliknij Create. Wygląd Nest albo Bento przełączasz w **Settings**. Skrót ⌘K (Ctrl+K) przeszukuje serwery, pliki i pluginy.

## Komendy

```text
blocky server create|rm       utwórz lub usuń serwer
blocky servers                lista serwerów
blocky versions --type TYP    wersje dla paper, purpur, vanilla, fabric, forge, neoforge
blocky start NAZWA            uruchom serwer z podłączoną konsolą
blocky web                    uruchom panel web
blocky service install|status|uninstall   panel jako usługa systemd (Linux)
blocky update                 zainstaluj najnowsze wydanie
blocky properties NAZWA [set KLUCZ WARTOŚĆ ...]
blocky files NAZWA [ŚCIEŻKA] [cat|write|mkdir|rename|rm|mv|cp|upload|download]
blocky backups NAZWA [create|restore|auto|rm]
blocky plugins NAZWA [add|search|install|updates|update|enable|disable|rm]
blocky network NAZWA [--port PORT] [--public]
blocky players NAZWA
blocky stats NAZWA
blocky logs NAZWA [PLIK]
```

Każda komenda przyjmuje `--home` i `--help`. Przykłady:

```bash
blocky properties survival set pvp false max-players 30
blocky plugins survival search essentials
blocky plugins survival install essentialsx
blocky backups survival create
blocky backups survival auto --every 6 --keep 10
blocky files survival upload ./my-config.yml config
```

## Na serwerze lub VPS

Panel jako usługa systemd, startująca razem z systemem i dostępna tylko lokalnie za nginx:

```bash
blocky service install --host 127.0.0.1 --port 8080 --behind-proxy
blocky service status
```

Usługa odmówi działania jako root i działa z `NoNewPrivileges` oraz `PrivateTmp`. Pełny poradnik z konfiguracją nginx (WebSocket, limit wgrywania, certbot, firewall): [docs/vps.md](docs/vps.md).

Bez nginx panel może sam serwować HTTPS:

```bash
blocky service install --cert /etc/letsencrypt/live/example.com/fullchain.pem --key /etc/letsencrypt/live/example.com/privkey.pem
```

Otwórz w firewallu porty Minecrafta (domyślnie 25565). Gdy przed panelem stoi nginx, nie otwieraj portu panelu.

## Użytkownicy i role

| Rola | Może |
|---|---|
| **admin** | wszystko, łącznie z użytkownikami i usuwaniem serwerów |
| **operator** | uruchamiać serwery, używać konsoli, edytować pliki i ustawienia, instalować pluginy, robić kopie |
| **viewer** | tylko oglądać serwery, konsolę, statystyki i pliki |

Operator może wgrywać pluginy i edytować pliki serwera, czyli w praktyce uruchamiać kod na maszynie. Dawaj tę rolę tylko zaufanym osobom. Każdy użytkownik może włączyć na swoim koncie logowanie dwuskładnikowe (TOTP, dowolna aplikacja uwierzytelniająca).

## Bezpieczeństwo

- Hasła są hashowane algorytmem Argon2.
- Logowanie ma limit prób na adres IP, a kodu TOTP nie da się użyć drugi raz.
- Ciasteczko sesji ma flagi `HttpOnly` i `SameSite=Strict`, a przy HTTPS także `Secure`. Żądania z innych domen są odrzucane.
- Odpowiedzi wysyłają nagłówki `X-Frame-Options: DENY`, `nosniff` i `Referrer-Policy: same-origin`.
- Operacje na plikach nie wychodzą poza folder serwera.
- `blocky update` i `install.sh` odrzucają pobrany plik, gdy jego suma SHA-256 nie zgadza się z wydaniem. Chroni to przed uszkodzonym lub podmienionym plikiem, ale nie przed przejęciem konta GitHub.

Luki zgłaszaj prywatnie przez [GitHub security advisories](https://github.com/mati9012/blocky/security/advisories/new).

## Dane

Wszystko jest w `~/.blocky`:

```text
~/.blocky/
  blocky.db              serwery, użytkownicy, statystyki, aktywność (SQLite)
  servers/NAZWA/server/  folder serwera Minecraft
  backups/NAZWA/         kopie zip
```

## Rozwój

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Testy uruchamiają prawdziwe binarki od początku do końca:

- CLI przez `assert_cmd`,
- panel web przez testy HTTP i WebSocket oraz headless Chrome (`chromiumoxide`),
- desktop przez testy UI bez ekranu i `blocky-desktop --smoke-test`.

Fikcyjna Java udaje Minecrafta, więc testy nie wymagają Javy ani internetu. CI uruchamia je na Linux, macOS i Windows. Wydania buduje GitHub Actions po wypchnięciu tagu `v*`.

## Licencja

[MIT](LICENSE). Blocky nie jest powiązany z Mojang ani Microsoft.
