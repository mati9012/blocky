# Blocky

> **Minecraft servers, made simple.**
>
> Lekki, cross-platformowy manager serwerów Minecraft dla Windows, macOS i Linux, z CLI dla serwerów Linux oraz self-hosted panelem webowym do zdalnego zarządzania bez SSH i SFTP.

---

## 1. Wizja projektu

Blocky ma być prostym narzędziem do uruchamiania i zarządzania serwerami Minecraft.

Główna zasada:

> **Użytkownik chce zarządzać serwerem Minecraft, a nie być administratorem Linuxa.**

Blocky ukrywa techniczne elementy infrastruktury:

- Docker,
- Java,
- procesy,
- porty,
- filesystem,
- konfigurację runtime,
- backupy,
- instalację pluginów/modów,
- SSH/SFTP.

Użytkownik dostaje prosty interfejs podobny do nowoczesnych aplikacji desktopowych i paneli administracyjnych.

### Docelowe możliwości

- Windows / macOS / Linux desktop
- Linux CLI/server
- self-hosted Web UI
- zdalne zarządzanie serwerem przez przeglądarkę
- brak potrzeby używania SSH/SFTP
- tworzenie serwera przez wizard
- Vanilla / Paper / Purpur / Fabric / Forge / NeoForge
- automatyczne zarządzanie Javą
- plugin manager
- mod manager
- file manager
- backup manager
- konsola realtime
- statystyki CPU/RAM/TPS/player count
- konfiguracja Minecraft bez ręcznej edycji plików
- opcjonalne Docker/Podman/local runtime
- wiele serwerów w jednym panelu

---

# 2. Produkt

Blocky powinien występować w trzech głównych formach.

## 2.1 Desktop App

Platformy:

- Windows
- macOS
- Linux

Aplikacja służy do:

- zarządzania lokalnymi serwerami,
- zarządzania zdalnymi instalacjami Blocky,
- tworzenia serwerów,
- konfiguracji,
- zarządzania plikami,
- pluginami/modami,
- backupami,
- logami i konsolą.

Desktop powinien być natywnie lekki i nie wymagać uruchamiania przeglądarki.

---

## 2.2 Linux CLI / Server

Na VPS lub dedykowanym serwerze użytkownik instaluje Blocky:

```bash
blocky install
```

Po instalacji uruchamia się:

```text
Blocky Server
├── REST API
├── WebSocket
├── Web UI
├── Server Manager
├── File Manager
├── Plugin/Mod Manager
├── Backup Manager
└── Runtime
```

Użytkownik może wejść w przeglądarce na:

```text
http://SERVER_IP:PORT
```

i dostać ten sam panel funkcjonalny co w aplikacji desktopowej.

---

## 2.3 Self-hosted Web

Self-hosted jest kluczowym elementem projektu.

Instalacja na VPS:

```bash
blocky install
```

Następnie:

```text
http://123.123.123.123:8080
```

Panel pozwala zarządzać serwerem bez:

- SSH,
- SFTP,
- ręcznego Docker Compose,
- ręcznej instalacji Javy,
- ręcznej konfiguracji usług systemowych.

---

# 3. Główna grupa użytkowników

## Primary user

Osoba, która:

> „Chce postawić własny serwer Minecraft, ale nie chce być administratorem Linuxa.”

Przykłady:

- właściciel małego serwera ze znajomymi,
- twórca serwera survival,
- osoba posiadająca VPS,
- administrator małej społeczności,
- użytkownik Minecraft modded,
- osoba, która nie zna Dockera,
- osoba, która nie chce uczyć się SSH.

## Secondary users

- bardziej techniczni administratorzy,
- małe hostingi,
- twórcy modpacków,
- zespoły prowadzące kilka serwerów,
- homelab użytkownicy.

---

# 4. Najważniejszy UX

Blocky nie powinien eksponować infrastruktury.

### Użytkownik NIE powinien musieć znać:

```text
Docker
container
volume
mount
JAVA_OPTS
systemd
iptables
nginx
SFTP
SSH
chmod
chown
tmux
screen
```

### Użytkownik powinien widzieć:

```text
Server
RAM
CPU
Players
TPS
Plugins
Mods
Files
Backups
Settings
Console
Network
```

---

# 5. Tworzenie serwera

Najważniejszy workflow:

```text
Create Minecraft Server
```

Wizard:

### Step 1 — Name

```text
Server name:
[ Survival ]
```

### Step 2 — Minecraft version

```text
Minecraft version:
[ 1.21.x ▼ ]
```

### Step 3 — Server software

```text
○ Vanilla
● Paper
○ Purpur
○ Fabric
○ Forge
○ NeoForge
```

### Step 4 — Java

Blocky automatycznie wykrywa wymagania.

```text
Java:
✓ Java 21
```

Jeżeli brakuje Javy, aplikacja może ją przygotować zgodnie z wymaganiami danego runtime.

### Step 5 — Resources

```text
RAM:
[ 4 GB ]

CPU:
[ Auto ]
```

### Step 6 — Basic settings

```text
Gamemode:
[ Survival ]

Difficulty:
[ Normal ]

PvP:
[ ON ]

Whitelist:
[ OFF ]

Online mode:
[ ON ]

View distance:
[ 10 ]

Simulation distance:
[ 8 ]
```

### Step 7 — Create

Blocky:

1. przygotowuje katalog,
2. przygotowuje runtime,
3. pobiera odpowiedni server software,
4. przygotowuje Javę,
5. generuje konfigurację,
6. przygotowuje runtime,
7. uruchamia serwer,
8. wykrywa status,
9. pokazuje dashboard.

---

# 6. Dashboard

Dashboard pojedynczego serwera:

```text
┌──────────────────────────────────────────┐
│ Survival                                 │
│ ● Running                                │
├──────────────────────────────────────────┤
│ CPU              32%                     │
│ RAM              5.2 / 8 GB              │
│ Players          4 / 20                  │
│ TPS              19.8                    │
│ Uptime           2h 31m                  │
├──────────────────────────────────────────┤
│ [ Stop ] [ Restart ] [ Console ]         │
└──────────────────────────────────────────┘
```

Powinny być dostępne:

- status,
- uptime,
- CPU,
- RAM,
- TPS,
- players,
- ping,
- port,
- adres serwera,
- runtime,
- Minecraft version.

---

# 7. Console

Konsola musi działać realtime.

Architektura:

```text
Minecraft process
       │
       ▼
Blocky Runtime
       │
       ▼
Event Bus
       │
       ▼
WebSocket
       │
       ▼
Desktop / Browser
```

Użytkownik widzi:

```text
[21:32:10] <Steve> hello
[21:32:13] Player joined
[21:32:15] Saving world
```

Możliwe jest również wysyłanie komend:

```text
> whitelist add Steve
```

---

# 8. File Manager

File manager ma być alternatywą dla SFTP.

Przykład:

```text
📁 world
📁 world_nether
📁 world_the_end
📁 plugins
📁 config
📄 server.properties
📄 whitelist.json
📄 ops.json
📄 eula.txt
```

Operacje:

- upload,
- download,
- rename,
- delete,
- create folder,
- move,
- copy,
- edit,
- drag & drop.

Dla tekstowych plików można mieć wbudowany edytor.

### Ważne

Nie należy ograniczać zaawansowanego użytkownika.

Powinien istnieć:

```text
Advanced → Raw files
```

Dzięki temu prosty UX nie blokuje zaawansowanej konfiguracji.

---

# 9. Plugin Manager

To jedna z najważniejszych funkcji produktu.

Użytkownik:

```text
Plugins
→ Add Plugin
```

Wyszukuje:

```text
EssentialsX
```

Blocky powinien sprawdzić:

- wersję Minecraft,
- typ serwera,
- wersję pluginu,
- wymagania Javy,
- zależności,
- kompatybilność.

Następnie:

```text
EssentialsX
Minecraft: 1.21.x
Paper
✓ Compatible

[ Install ]
```

### Plugin lifecycle

```text
Search
  ↓
Compatibility check
  ↓
Download
  ↓
Verify
  ↓
Backup
  ↓
Install
  ↓
Restart/reload if supported
  ↓
Verify
```

---

# 10. Mod Manager

Dla Fabric / Forge / NeoForge potrzebny jest podobny system.

Powinien obsługiwać:

- wyszukiwanie,
- instalowanie,
- aktualizowanie,
- usuwanie,
- sprawdzanie kompatybilności,
- zależności,
- wersje Minecraft,
- loader version.

W późniejszej fazie można dodać import modpacków.

---

# 11. Backup Manager

Użytkownik powinien mieć:

```text
Backups

Today
├── 21:00  Survival
├── 18:00  Survival
└── 12:00  Survival

Yesterday
└── 22:00  Survival
```

Operacje:

- Create backup
- Restore
- Delete
- Download
- Automatic backups

Opcjonalnie:

```text
Automatic backup
[ ON ]

Every:
[ 6 hours ]

Keep:
[ 10 backups ]
```

### Backup bezpieczeństwa

Przed:

- plugin update,
- mod update,
- większą zmianą konfiguracji,
- restore,

można automatycznie utworzyć backup.

---

# 12. Networking

MVP:

```text
Minecraft Port:
25565
```

Panel:

```text
Web Port:
8080
```

Późniejsze funkcje:

- UPnP,
- LAN discovery,
- port forwarding assistant,
- reverse proxy,
- DNS,
- tunnel,
- public server address,
- connection diagnostics.

---

# 13. Remote Servers

Desktop powinien umożliwiać dodawanie zdalnych instalacji:

```text
Add Server

Address:
[ 123.123.123.123 ]

Port:
[ 8080 ]

[ Connect ]
```

Po połączeniu użytkownik widzi serwer tak, jakby był lokalny.

Przykład:

```text
My Servers

🟢 Home
   Local

🟢 VPS
   123.123.123.123

🟢 Dedicated
   mc.example.com
```

---

# 14. Bezpieczeństwo

Self-hosted panel nie może być domyślnie publicznym panelem bez uwierzytelnienia.

Pierwsza instalacja:

```text
Blocky Setup

Create administrator

Username:
[ admin ]

Password:
[ *************** ]

[ Create Account ]
```

MVP:

- login,
- password hashing,
- sessions,
- CSRF protection dla odpowiednich endpointów,
- WebSocket authentication,
- permission checks,
- secure password storage,
- rate limiting.

Później:

- 2FA,
- passkeys,
- API tokens,
- role,
- read-only users,
- audit log,
- IP restrictions.

### HTTPS

W produkcji panel powinien wspierać HTTPS.

Możliwe scenariusze:

```text
Browser
   │ HTTPS
   ▼
Reverse Proxy
   │
   ▼
Blocky Server
```

lub bezpośredni TLS, jeśli zostanie zaimplementowany.

---

# 15. Architektura

Najważniejsza decyzja architektoniczna:

> Desktop, CLI i Web powinny korzystać z tego samego Rustowego core.

Nie budować osobnej logiki dla każdej platformy.

```text
                    Blocky Core
                         │
          ┌──────────────┼──────────────┐
          │              │              │
       Desktop          CLI          Server
          │              │              │
          │              │              └── Web UI
          │              │
          └──────────────┴──────────────┐
                                        │
                                  Runtime Layer
                                        │
                         ┌──────────────┼──────────────┐
                         │              │              │
                       Local          Docker         Podman
```

---

# 16. Runtime abstraction

Nie należy uzależniać całego projektu od Dockera.

Podstawowy interfejs:

```rust
#[async_trait]
pub trait ServerRuntime {
    async fn create_server(
        &self,
        config: ServerConfig,
    ) -> Result<ServerId>;

    async fn start(
        &self,
        id: ServerId,
    ) -> Result<()>;

    async fn stop(
        &self,
        id: ServerId,
    ) -> Result<()>;

    async fn restart(
        &self,
        id: ServerId,
    ) -> Result<()>;

    async fn logs(
        &self,
        id: ServerId,
    ) -> Result<LogStream>;

    async fn stats(
        &self,
        id: ServerId,
    ) -> Result<ServerStats>;
}
```

Implementacje:

```text
LocalRuntime
DockerRuntime
PodmanRuntime
```

Dzięki temu można rozpocząć od jednej technologii i później rozszerzać projekt.

---

# 17. Recommended Runtime Strategy

### Desktop

Preferowany tryb:

```text
LocalRuntime
```

lub opcjonalnie:

```text
DockerRuntime
```

### Linux server

Możliwe:

```text
LocalRuntime
```

oraz:

```text
DockerRuntime
```

Najważniejsze jest, aby użytkownik nie musiał wiedzieć, którego runtime używa.

---

# 18. Stack

## Core

```text
Rust
Tokio
Serde
Tracing
Anyhow / thiserror
```

## Desktop

```text
GPUI
```

GPUI powinno być używane do lekkiego, nowoczesnego UI desktopowego.

Docelowy styl:

- dark mode,
- minimalizm,
- szybkie przejścia,
- mało wizualnego bałaganu,
- nowoczesny panel administracyjny.

## Web

Możliwe podejście:

```text
Rust backend
+
TypeScript frontend
```

Frontend może być np.:

```text
React / Solid / Svelte
```

Wybór powinien zależeć od finalnego zespołu i potrzeb UI.

Ważne jest, aby Web UI było współdzielone przez:

- self-hosted server,
- ewentualnie desktop embedded web components, jeśli architektura będzie tego wymagać.

## API

```text
HTTP REST
WebSocket
```

REST:

```text
GET    /api/servers
POST   /api/servers
GET    /api/servers/:id
POST   /api/servers/:id/start
POST   /api/servers/:id/stop
POST   /api/servers/:id/restart
DELETE /api/servers/:id
```

WebSocket:

```text
/ws/servers/:id
```

Do:

- logów,
- statystyk,
- statusów,
- player events,
- console input,
- realtime events.

## HTTP client

```text
reqwest
```

## Database

MVP:

```text
SQLite
SQLx
```

Później opcjonalnie:

```text
PostgreSQL
```

Self-hosted instalacja powinna domyślnie działać na SQLite.

---

# 19. Suggested Rust workspace

```text
blocky/
│
├── Cargo.toml
│
├── crates/
│   ├── core/
│   │   ├── server/
│   │   ├── config/
│   │   ├── events/
│   │   └── errors/
│   │
│   ├── runtime/
│   │   ├── traits/
│   │   ├── local/
│   │   ├── docker/
│   │   └── podman/
│   │
│   ├── minecraft/
│   │   ├── versions/
│   │   ├── java/
│   │   ├── vanilla/
│   │   ├── paper/
│   │   ├── fabric/
│   │   ├── forge/
│   │   └── neoforge/
│   │
│   ├── plugins/
│   ├── mods/
│   ├── files/
│   ├── backups/
│   ├── networking/
│   ├── auth/
│   ├── database/
│   └── api/
│
├── apps/
│   ├── desktop/
│   ├── cli/
│   └── server/
│
├── web/
│   └── ...
│
└── migrations/
```

---

# 20. Core domain model

Podstawowe modele:

```rust
struct MinecraftServer {
    id: ServerId,
    name: String,
    version: MinecraftVersion,
    server_type: ServerType,
    runtime: RuntimeType,
    status: ServerStatus,
    memory: MemoryConfig,
    port: u16,
    directory: PathBuf,
}
```

```rust
enum ServerType {
    Vanilla,
    Paper,
    Purpur,
    Fabric,
    Forge,
    NeoForge,
}
```

```rust
enum ServerStatus {
    Creating,
    Starting,
    Running,
    Stopping,
    Stopped,
    Crashed,
    Error,
}
```

---

# 21. Event system

Centralny event bus powinien umożliwiać komunikację między modułami.

Przykładowe eventy:

```text
ServerCreated
ServerStarting
ServerStarted
ServerStopping
ServerStopped
ServerCrashed

PlayerJoined
PlayerLeft

LogReceived

BackupStarted
BackupCompleted
BackupFailed

PluginInstalled
PluginUpdated
PluginRemoved

FileUploaded
FileDeleted
```

Dzięki temu WebSocket, desktop UI, logowanie i monitoring nie muszą być bezpośrednio powiązane.

---

# 22. File Manager API

Przykładowe endpointy:

```text
GET    /api/servers/:id/files
GET    /api/servers/:id/files/*path
POST   /api/servers/:id/files/upload
POST   /api/servers/:id/files/folder
PATCH  /api/servers/:id/files
DELETE /api/servers/:id/files
```

Należy zwracać uwagę na:

- path traversal,
- symlinki,
- uprawnienia,
- maksymalny rozmiar uploadu,
- bezpieczne ścieżki bazowe.

Nigdy nie pozwalać API na arbitralny dostęp do filesystemu hosta.

---

# 23. Database

SQLite powinien przechowywać m.in.:

```text
users
sessions
servers
server_settings
runtime_config
backups
plugins
mods
audit_logs
remote_servers
```

Dane świata Minecraft nie powinny być przechowywane w bazie.

Świat pozostaje na filesystemie serwera.

---

# 24. Server directory

Przykładowa struktura:

```text
~/.blocky/
│
├── blocky.db
│
├── servers/
│   ├── survival/
│   │   ├── server/
│   │   ├── backups/
│   │   ├── logs/
│   │   └── metadata.json
│   │
│   └── modded/
│       ├── server/
│       ├── backups/
│       ├── logs/
│       └── metadata.json
│
└── cache/
```

Na Linuxie można później umożliwić konfigurację własnej lokalizacji danych.

---

# 25. Java Manager

Blocky powinien zarządzać Javą zamiast wymagać ręcznej instalacji.

Funkcje:

- wykrywanie zainstalowanych JDK/JRE,
- sprawdzanie wersji,
- wybór odpowiedniej wersji,
- pobieranie kompatybilnego runtime,
- aktualizacja,
- izolowanie wersji między serwerami.

Przykład:

```text
Survival
Minecraft 1.21.x

Java:
✓ Java 21
```

Nie należy zakładać jednej wersji Javy dla wszystkich serwerów.

---

# 26. Minecraft version provider

Potrzebna jest warstwa abstrakcji dla źródeł informacji o wersjach.

```rust
trait MinecraftProvider {
    async fn versions(&self) -> Result<Vec<MinecraftVersion>>;
    async fn server_builds(
        &self,
        version: MinecraftVersion,
        server_type: ServerType,
    ) -> Result<Vec<ServerBuild>>;
}
```

Provider może później obsługiwać różne źródła.

Nie należy na sztywno wiązać całego systemu z jednym API.

---

# 27. Plugin provider

Podobna abstrakcja:

```rust
trait PluginProvider {
    async fn search(
        &self,
        query: &str,
    ) -> Result<Vec<Plugin>>;

    async fn versions(
        &self,
        plugin: PluginId,
    ) -> Result<Vec<PluginVersion>>;

    async fn download(
        &self,
        plugin: PluginId,
        version: PluginVersion,
    ) -> Result<DownloadedFile>;
}
```

Pozwala to później obsługiwać różne źródła pluginów.

---

# 28. Docker integration

Jeśli Docker jest używany, komunikacja powinna odbywać się przez Docker Engine API, a nie przez generowanie losowych shell commands.

Warstwa:

```text
Blocky
   │
   ▼
DockerRuntime
   │
   ▼
Docker Engine API
```

Blocky zarządza:

- container lifecycle,
- volumes,
- resource limits,
- logs,
- networking.

Użytkownik nie widzi tych szczegółów.

---

# 29. Local runtime

LocalRuntime uruchamia proces Minecraft bez kontenera.

Przykład:

```text
Blocky
   │
   ▼
Java Process
   │
   ▼
server.jar
```

Powinien kontrolować:

- stdin,
- stdout,
- stderr,
- process lifecycle,
- memory limits,
- working directory,
- environment,
- graceful shutdown.

---

# 30. CLI

CLI powinno obsługiwać zarówno instalację serwera, jak i podstawową administrację.

Przykłady:

```bash
blocky install
blocky uninstall
blocky status
blocky logs
blocky start
blocky stop
blocky restart
blocky servers
blocky doctor
```

Tworzenie serwera:

```bash
blocky server create
```

Opcjonalnie:

```bash
blocky server create \
  --name survival \
  --minecraft 1.21.x \
  --type paper \
  --memory 8G
```

CLI powinno być przyjazne również dla skryptów.

---

# 31. System service

Na Linuxie Blocky Server powinien móc zainstalować się jako usługa systemowa.

Docelowo:

```text
systemd
```

Użytkownik nie powinien musieć sam pisać unit file.

CLI:

```bash
blocky service install
```

oraz:

```bash
blocky service status
```

---

# 32. Aktualizacje

Blocky powinien mieć własny update mechanism.

Komponenty:

```text
Blocky App
Blocky Server
Blocky CLI
```

Możliwe jest późniejsze automatyczne aktualizowanie.

Ważne:

- rollback,
- wersjonowanie,
- migracje DB,
- kompatybilność klient/server API.

---

# 33. Client / Server compatibility

Desktop i self-hosted server mogą mieć różne wersje.

API powinno mieć wersjonowanie:

```text
/api/v1/...
```

Przy połączeniu:

```text
Client version: 1.4
Server version: 1.3
```

klient powinien sprawdzić kompatybilność.

---

# 34. Remote authentication

Desktop nie powinien przechowywać zwykłego hasła w plaintext.

Preferowane:

- OS keychain,
- encrypted credential storage,
- token/session storage.

Windows:

```text
Windows Credential Manager
```

macOS:

```text
Keychain
```

Linux:

```text
Secret Service / keyring
```

---

# 35. UI / Design

Styl:

- dark,
- minimal,
- nowoczesny,
- techniczny, ale nie „terminalowy”.

Inspiracje:

- Zed,
- Linear,
- Raycast,
- nowoczesne panele administracyjne.

### Kolory

```text
Obsidian     #090A0F
Charcoal     #101218
Graphite     #161922

Snow         #F2F3F5
Muted        #9298A5

Accent       #8B5CF6
Accent Light #A78BFA

Success      #34D399
Warning      #FBBF24
Error        #F87171
```

Akcent powinien być używany subtelnie:

- active item,
- focus,
- buttons,
- status,
- highlights.

Nie zalewać całego UI fioletem.

---

# 36. Navigation

Desktop/Web:

```text
Workspace
│
├── Dashboard
├── Servers
├── Backups
├── Plugins
├── Mods
├── Files
├── Activity
└── Settings
```

Po wejściu w serwer:

```text
Survival
│
├── Overview
├── Console
├── Players
├── Files
├── Plugins
├── Mods
├── Backups
├── Settings
└── Network
```

---

# 37. MVP

Pierwsza wersja nie powinna próbować obsługiwać wszystkiego.

## MVP 1

### Platformy

- Linux Server
- Windows Desktop
- macOS Desktop
- Linux Desktop

### Runtime

- LocalRuntime

### Minecraft

- Vanilla
- Paper

### Funkcje

- create server,
- start,
- stop,
- restart,
- console,
- logs,
- RAM configuration,
- Java detection,
- server.properties editor,
- basic file manager,
- basic Web UI,
- authentication,
- WebSocket,
- SQLite.

---

# 38. MVP 2

- DockerRuntime
- remote servers
- plugin manager
- backups
- player list
- CPU/RAM statistics
- automatic backups
- better network configuration.

---

# 39. MVP 3

- Fabric
- Forge
- NeoForge
- Purpur
- mod manager
- modpack import
- automatic updates
- advanced permissions
- 2FA
- HTTPS helper.

---

# 40. Future

Możliwe funkcje:

### Hosting-like features

- server templates,
- one-click deployments,
- server cloning,
- import/export,
- migration assistant.

### Networking

- tunnels,
- UPnP,
- DNS,
- reverse proxy,
- automatic TLS.

### Team management

- multiple users,
- roles,
- permissions,
- audit logs.

### Cloud

Opcjonalny Blocky Cloud:

```text
Blocky Cloud
       │
       ├── Home Server
       ├── VPS
       ├── Dedicated
       └── Other Server
```

Cloud nie musi hostować Minecrafta.

Może tylko:

- pomagać w discovery,
- autoryzacji,
- zarządzaniu urządzeniami,
- synchronizacji metadanych.

---

# 41. Security principles

Projekt powinien od początku zakładać, że Blocky może być wystawiony do Internetu.

Najważniejsze zasady:

1. Domyślne uwierzytelnienie.
2. Nigdy nie wykonywać arbitralnego shell command z inputu użytkownika.
3. Walidować wszystkie ścieżki filesystemu.
4. Izolować serwery.
5. Ograniczać uploady.
6. Walidować pluginy i pobierane pliki.
7. Nie przechowywać haseł plaintext.
8. Używać bezpiecznych tokenów.
9. Logować operacje administracyjne.
10. Rozdzielać permissions API.
11. Walidować dane z zewnętrznych providerów.
12. Nie zakładać, że klient desktopowy jest zaufany.
13. Server-side authorization musi być wykonywane dla każdej operacji.
14. WebSocket musi również respektować permissions.
15. Nie udostępniać całego filesystemu hosta przez File Manager.

---

# 42. Developer experience

Repozytorium powinno być łatwe do uruchomienia.

Podstawowe wymagania:

```text
Rust stable
Node.js / Bun
Git
```

Uruchomienie core:

```bash
cargo check
cargo test
```

Desktop:

```bash
cargo run -p blocky-desktop
```

Server:

```bash
cargo run -p blocky-server
```

CLI:

```bash
cargo run -p blocky-cli -- --help
```

Web:

```bash
cd web
npm install
npm run dev
```

Dokładne komendy mogą zostać zmienione wraz z finalnym workspace.

---

# 43. Testy

## Unit tests

Testować:

- config parsing,
- version matching,
- resource config,
- path validation,
- permissions,
- plugin compatibility,
- backup logic.

## Integration tests

Testować:

- create server,
- start,
- stop,
- restart,
- logs,
- filesystem,
- backup,
- REST API,
- WebSocket.

## Security tests

Szczególnie:

- path traversal,
- command injection,
- unauthorized file access,
- unauthorized server control,
- invalid tokens,
- oversized uploads,
- malicious filenames.

---

# 44. Observability

Rust:

```text
tracing
tracing-subscriber
```

Logi powinny mieć poziomy:

```text
ERROR
WARN
INFO
DEBUG
TRACE
```

W produkcji użytkownik powinien mieć możliwość zebrania:

```text
Blocky Diagnostics
```

które eksportują:

- Blocky version,
- OS,
- runtime,
- Java version,
- server state,
- relevant logs.

Bez eksportowania sekretów.

---

# 45. Error handling

Błędy powinny być tłumaczone na język użytkownika.

Nie:

```text
Os { code: 2, kind: NotFound }
```

tylko:

```text
Java runtime was not found.

Blocky can install a compatible Java runtime automatically.

[ Install Java ]
```

Deweloper nadal powinien dostać szczegółowy error w logach.

---

# 46. Product philosophy

Blocky powinien zawsze preferować:

```text
Simple by default
Powerful when needed
```

Czyli:

### Beginner

```text
Create Server
→ Choose version
→ Choose RAM
→ Start
```

### Advanced

```text
Advanced Settings
→ Raw server.properties
→ Runtime
→ Environment
→ JVM arguments
→ Files
```

Nie odbierać kontroli zaawansowanym użytkownikom, ale nie zmuszać początkujących do poznawania infrastruktury.

---

# 47. Główna przewaga produktu

Blocky nie powinien konkurować wyłącznie funkcjami.

Największą wartością jest UX.

Obecny model:

```text
VPS
 ↓
SSH
 ↓
Linux
 ↓
Java
 ↓
Docker
 ↓
Files
 ↓
server.jar
 ↓
plugins
 ↓
backups
```

Blocky:

```text
VPS
 ↓
Blocky
 ↓
Minecraft Server
```

To jest sedno produktu.

---

# 48. Docelowy model mentalny

Użytkownik nie powinien myśleć:

> „Mam kontener Minecrafta.”

Powinien myśleć:

> „Mam serwer Minecraft.”

I właśnie to powinien zapewnić Blocky.

---

# 49. Możliwa integracja z OWLY

Blocky może później stać się narzędziem dla OWLY.

Przykład:

```text
User:

"Owly, stwórz survival 1.21, 8 GB RAM.
Zainstaluj EssentialsX, LuckPerms i CoreProtect.
Włącz whitelistę."
```

OWLY:

```text
create_server()
set_memory(8GB)
install_paper()
install_plugin("EssentialsX")
install_plugin("LuckPerms")
install_plugin("CoreProtect")
set_whitelist(true)
start_server()
```

Blocky udostępnia wtedy bezpieczny tool/API layer.

Przykładowe narzędzia:

```text
create_server
start_server
stop_server
restart_server
get_server_status
get_logs
send_console_command
install_plugin
remove_plugin
update_plugin
list_files
read_file
write_file
create_backup
restore_backup
update_server_settings
```

To może być później bardzo mocnym połączeniem:

```text
OWLY
  ↓
Blocky API
  ↓
Minecraft Server
```

---

# 50. Roadmap

## Phase 0 — Architecture

- [ ] Rust workspace
- [ ] Core crate
- [ ] Domain models
- [ ] Runtime trait
- [ ] LocalRuntime
- [ ] SQLite
- [ ] basic event bus
- [ ] error system

## Phase 1 — Minecraft engine

- [ ] Minecraft version provider
- [ ] Java detection
- [ ] Java manager
- [ ] Vanilla server creation
- [ ] Paper server creation
- [ ] start/stop/restart
- [ ] logs
- [ ] console input
- [ ] server.properties

## Phase 2 — Server

- [ ] REST API
- [ ] WebSocket
- [ ] authentication
- [ ] server management API
- [ ] filesystem API
- [ ] statistics API

## Phase 3 — Web UI

- [ ] login
- [ ] dashboard
- [ ] server list
- [ ] server overview
- [ ] console
- [ ] files
- [ ] settings

## Phase 4 — Desktop

- [ ] GPUI shell
- [ ] local server management
- [ ] remote server connection
- [ ] server list
- [ ] dashboard
- [ ] console
- [ ] files

## Phase 5 — Plugins

- [ ] provider abstraction
- [ ] search
- [ ] compatibility
- [ ] install
- [ ] update
- [ ] remove
- [ ] automatic backup

## Phase 6 — Backups

- [ ] manual backup
- [ ] restore
- [ ] scheduled backups
- [ ] retention
- [ ] backup UI

## Phase 7 — Advanced

- [ ] Docker runtime
- [ ] Fabric
- [ ] Forge
- [ ] NeoForge
- [ ] Purpur
- [ ] mods
- [ ] modpacks
- [ ] networking tools
- [ ] roles
- [ ] 2FA
- [ ] HTTPS helper

---

# 51. Definition of Done dla MVP

MVP jest gotowe, jeśli nowy użytkownik może:

1. Zainstalować Blocky na Linux VPS.
2. Otworzyć panel w przeglądarce.
3. Utworzyć konto administratora.
4. Utworzyć serwer Minecraft.
5. Wybrać wersję Minecraft.
6. Wybrać Vanilla/Paper.
7. Wybrać ilość RAM.
8. Uruchomić serwer.
9. Zobaczyć realtime console.
10. Zobaczyć status serwera.
11. Edytować podstawowe ustawienia.
12. Przeglądać pliki.
13. Wgrać plik.
14. Zrestartować serwer.
15. Utworzyć backup.
16. Przywrócić backup.
17. Połączyć się z serwerem z aplikacji desktopowej.
18. Zarządzać serwerem bez SSH i SFTP.

---

# 52. Pierwszy milestone developerski

Pierwszym celem nie powinno być stworzenie całego UI.

Najpierw należy udowodnić core:

```text
blocky server create
        ↓
Minecraft server created
        ↓
Java detected
        ↓
server starts
        ↓
logs available
        ↓
server stops
        ↓
server restarts
```

Dopiero później:

```text
REST
 ↓
WebSocket
 ↓
Web UI
 ↓
Desktop
```

Dzięki temu logika biznesowa pozostaje niezależna od interfejsu.

---

# 53. Najważniejsza decyzja projektowa

Nie budować:

> „aplikacji, która odpala Minecrafta.”

Budować:

> **platformę do zarządzania serwerami Minecraft, która ma lokalny desktop, CLI i self-hosted web jako różne interfejsy do tego samego core.**

To pozwala później rozszerzyć produkt bez przebudowy architektury.

---

# 54. Jednozdaniowy opis

> **Blocky to lekki, cross-platformowy manager serwerów Minecraft, który pozwala tworzyć, uruchamiać i zarządzać serwerami lokalnie lub zdalnie przez prosty panel webowy — bez potrzeby używania SSH, SFTP ani znajomości Dockera.**

---

# 55. Tagline

Główny:

> **Minecraft servers, made simple.**

Alternatywy:

> **Your Minecraft server. Without the hassle.**

> **Minecraft servers without SSH.**

> **Run. Manage. Play.**

> **Your server, not your infrastructure.**
