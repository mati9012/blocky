# Blocky

> **Minecraft servers, made simple.**

Lekki, cross-platformowy manager serwerów Minecraft dla Windows, macOS i Linux, z CLI oraz self-hosted panelem webowym. Bez SSH, SFTP i znajomości Dockera.

Status: Phase 0 (architektura). Pełna specyfikacja: [docs/spec.md](docs/spec.md). Instalacja na VPS za nginx: [docs/vps.md](docs/vps.md).

## Development

Wymagany Rust stable.

```bash
cargo test
cargo run -p blocky-cli -- --help
```

## Licencja

MIT
