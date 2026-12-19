<p align="center"><img src="assets/icon-256.png" width="112" alt="Blocky logo"></p>

<h1 align="center">Blocky</h1>

<p align="center"><b>Minecraft servers, made simple.</b><br>
Create, run and manage Minecraft servers on Windows, macOS and Linux from a desktop app, a web panel or the command line.</p>

<p align="center">
<a href="https://github.com/mati9012/blocky/releases/latest">Download</a> ·
<a href="https://mati9012.github.io/blocky/">Documentation</a> ·
<a href="README.pl.md">Polski</a>
</p>

![Blocky web panel](docs/screenshots/web-overview.jpg)

## What it is

Blocky is a single Rust core with three faces:

- **`blocky`**: a command line tool that does everything, including running the web panel.
- **`blocky-server`**: a self-hosted web panel for a home PC or a VPS, with users, roles and two-factor sign-in.
- **`blocky-desktop`**: a native desktop app with two looks, Nest (default) and Bento.

All three share the same data folder (`~/.blocky`), so a server created in one shows up in the others. You don't need SSH, SFTP or Docker.

## Features

- **Servers**: Paper, Purpur, Vanilla, Fabric, Forge and NeoForge, any version the vendor offers. Blocky downloads the server jar and picks the Java version each Minecraft version needs.
- **Live console**: start, stop and restart; send commands; logs stream live.
- **Plugins and mods**: browse Modrinth with icons, live search and paging. Blocky installs a version that fits your server, along with what it requires, and checks for updates.
- **Files**: browse, edit text files, upload by drag and drop, download, rename, move, copy and delete.
- **Backups**: one-click zip backups and restore, plus automatic backups of the running server every few hours that keep only the newest.
- **Settings**: edit `server.properties` through a form.
- **Players**: see who is online.
- **Network**: the addresses players join with (local, LAN, public) and changing the port.
- **Stats**: CPU, memory and player charts for 1 h, 24 h and 7 days, plus free memory and disk.
- **Activity**: a log of who did what, with notifications.
- **Web panel**: users with admin, operator and viewer roles; TOTP two-factor sign-in; HTTPS; works behind nginx.
- **Remote**: the desktop app can also manage servers on a Blocky panel running elsewhere.
- **Updates**: `blocky update` installs the newest release after checking its SHA-256 checksum.

## Screenshots

| Home | Console |
|---|---|
| ![Home](docs/screenshots/web-home.jpg) | ![Console](docs/screenshots/web-console.jpg) |
| **Plugins from Modrinth** | **Files** |
| ![Plugins](docs/screenshots/web-plugins.jpg) | ![Files](docs/screenshots/web-files.jpg) |
| **Backups** | **Desktop app** |
| ![Backups](docs/screenshots/web-backups.jpg) | ![Desktop](docs/screenshots/desktop-home.jpg) |

## Requirements

- **Java** to run Minecraft: Java 21 for Minecraft 1.20.5 to 1.21.x, Java 17 for 1.18 to 1.20.4, Java 25 for 26.x and later. Blocky tells you when the Java it finds is too old.
  - macOS: `brew install openjdk@21`
  - Debian or Ubuntu: `sudo apt install openjdk-21-jre-headless`
  - Windows: [Adoptium Temurin 21](https://adoptium.net/)
- **Prebuilt binaries**: Linux x86_64 and ARM64, macOS on Apple Silicon, Windows x86_64.

## Install

### Linux and macOS: one line

```bash
curl -fsSL https://raw.githubusercontent.com/mati9012/blocky/main/install.sh | sh
```

The script downloads the `blocky` binary for your system and checks it against `SHA256SUMS` from the release. It installs to `/usr/local/bin` when that folder is writable, otherwise to `~/.local/bin`.

To read the script before running it:

```bash
curl -fsSL https://raw.githubusercontent.com/mati9012/blocky/main/install.sh -o install.sh
less install.sh
sh install.sh
```

### Desktop app

Download from the [latest release](https://github.com/mati9012/blocky/releases/latest):

| System | File |
|---|---|
| macOS (Apple Silicon) | `Blocky-macos-aarch64.app.zip`: unzip it and move `Blocky.app` to Applications |
| Windows | `blocky-desktop-windows-x86_64.exe` |
| Linux x86_64 / ARM64 | `blocky-desktop-linux-x86_64` / `blocky-desktop-linux-aarch64` |

The builds are not signed with an Apple Developer ID yet. The first time you open Blocky, macOS says it cannot verify the developer: click Done, then open **System Settings → Privacy & Security** and click **Open Anyway**. Or run:

```bash
xattr -dr com.apple.quarantine /Applications/Blocky.app
```

On Windows, choose **More info → Run anyway** in SmartScreen.

### Manual download

Every release has `blocky-*` (CLI), `blocky-server-*` (web panel only) and `blocky-desktop-*` for each system, plus `SHA256SUMS`. Download, check, make executable:

```bash
sha256sum --check --ignore-missing SHA256SUMS
chmod +x blocky-linux-x86_64
sudo mv blocky-linux-x86_64 /usr/local/bin/blocky
```

### From source

```bash
git clone https://github.com/mati9012/blocky
cd blocky
cargo install --path apps/cli
cargo install --path apps/desktop
```

You need Rust stable. On Linux the desktop app also needs these packages: `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype6-dev libasound2-dev libssl-dev pkg-config`.

## Quick start

### Command line

```bash
blocky versions --type paper | head
blocky server create --name survival --type paper --minecraft 1.21.4 --memory 4G --accept-eula
blocky start survival
```

`--accept-eula` means you accept the [Minecraft EULA](https://aka.ms/MinecraftEULA). `blocky start` attaches the console: type commands, type `restart` to restart, press Ctrl+C to stop.

### Web panel

```bash
blocky web
```

Open `http://localhost:8080`. The first time, the terminal prints a one-time **setup code**: enter it in the browser together with a username and password to create the administrator. Ctrl+C stops the panel and the servers it started.

| Option | Meaning |
|---|---|
| `--host 127.0.0.1` | listen only on this computer (default `0.0.0.0`, every interface) |
| `--port 8080` | port of the panel |
| `--cert fullchain.pem --key privkey.pem` | serve HTTPS directly |
| `--behind-proxy` | trust `X-Forwarded-*` headers from a reverse proxy on the same machine |
| `--java /path/to/java` | which Java runs the servers |
| `--home /path` | data folder (default `~/.blocky`) |

### Desktop

Open Blocky, click **New server**, pick a type, version and memory, accept the EULA and press Create. Switch between the Nest and Bento looks in **Settings**. Press ⌘K (Ctrl+K) to search across servers, files and plugins.

## Command reference

```text
blocky server create|rm       create or delete a server
blocky servers                list servers
blocky versions --type KIND   Minecraft versions for paper, purpur, vanilla, fabric, forge, neoforge
blocky start NAME             run a server with its console attached
blocky web                    run the web panel
blocky service install|status|uninstall   run the panel as a systemd service (Linux)
blocky update                 install the newest release
blocky properties NAME [set KEY VALUE ...]
blocky files NAME [PATH] [cat|write|mkdir|rename|rm|mv|cp|upload|download]
blocky backups NAME [create|restore|auto|rm]
blocky plugins NAME [add|search|install|updates|update|enable|disable|rm]
blocky network NAME [--port PORT] [--public]
blocky players NAME
blocky stats NAME
blocky logs NAME [FILE]
```

Every command accepts `--home` and `--help`. Examples:

```bash
blocky properties survival set pvp false max-players 30
blocky plugins survival search essentials
blocky plugins survival install essentialsx
blocky backups survival create
blocky backups survival auto --every 6 --keep 10
blocky files survival upload ./my-config.yml config
```

## Running on a server or VPS

Run the panel as a systemd service that starts at boot, listening only locally behind nginx:

```bash
blocky service install --host 127.0.0.1 --port 8080 --behind-proxy
blocky service status
```

The service refuses to run as root and runs with `NoNewPrivileges` and `PrivateTmp`. The full guide covers the nginx config with WebSocket support, upload size, certbot and the firewall: [docs/vps.md](docs/vps.md) (in Polish).

Without nginx, serve HTTPS directly:

```bash
blocky service install --cert /etc/letsencrypt/live/example.com/fullchain.pem --key /etc/letsencrypt/live/example.com/privkey.pem
```

Open the Minecraft ports (25565 by default) in your firewall, and do not open the panel port when nginx sits in front.

## Users and roles

| Role | Can |
|---|---|
| **admin** | everything, including users and deleting servers |
| **operator** | run servers, use the console, edit files and settings, install plugins, make backups |
| **viewer** | see servers, console output, stats and files, read only |

An operator can upload plugins and edit server files, which means they can run code on the machine. Give that role only to people you trust. Every user can turn on two-factor sign-in (TOTP, any authenticator app) under their account.

## Security

- Passwords are hashed with Argon2. Sign-in is rate limited per IP, and TOTP codes can't be reused.
- Session cookies are `HttpOnly` and `SameSite=Strict`, and `Secure` over HTTPS. Requests from other origins are refused.
- Responses send `X-Frame-Options: DENY`, `nosniff` and `Referrer-Policy: same-origin`.
- File operations stay inside the server folder.
- `blocky update` and `install.sh` refuse a download whose SHA-256 checksum doesn't match the release. Checksums guard against a broken or swapped download, not against a compromised GitHub account.

Report vulnerabilities privately through [GitHub security advisories](https://github.com/mati9012/blocky/security/advisories/new).

## Data

Everything lives in `~/.blocky`:

```text
~/.blocky/
  blocky.db              servers, users, stats, activity (SQLite)
  servers/NAME/server/   the Minecraft server folder
  backups/NAME/          zip backups
```

## Development

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests run the real binaries end to end:

- CLI: `assert_cmd`.
- Web panel: HTTP and WebSocket tests, plus headless Chrome (`chromiumoxide`).
- Desktop: headless UI tests plus `blocky-desktop --smoke-test`.

A fake Java stands in for Minecraft, so the tests need neither Java nor network access. CI runs them on Linux, macOS and Windows.

```text
crates/core    domain, SQLite, files, processes, Modrinth, backups
apps/cli       the blocky binary
apps/server    web panel (axum, REST /api/v1, static files in apps/server/web)
apps/desktop   desktop app (gpui-kit)
site           GitHub Pages documentation
```

Releases are built by GitHub Actions when a `v*` tag is pushed.

## License

[MIT](LICENSE). Blocky is not affiliated with Mojang or Microsoft.
