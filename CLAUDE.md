# Blocky — zasady projektu

Specyfikacja produktu: [docs/spec.md](docs/spec.md).

## Decyzje

- Pytaj użytkownika o każdą decyzję projektową, architektoniczną, zależność, nazwę i zakres. Nie podejmuj decyzji samodzielnie.
- Gdy specyfikacja jest niejasna albo dopuszcza kilka opcji, zapytaj zamiast wybierać.

## Styl pracy

- Tryb ponytail: najmniejsza kompletna zmiana, bez kodu „na później”, bez zbędnych abstrakcji i zależności.
- Kod czysty, bez komentarzy. Nazwy mają tłumaczyć intencję.
- Jeden Rustowy core współdzielony przez desktop, CLI i serwer. Bez osobnej logiki per platforma.

## Testy

- Każda funkcja ma test e2e uruchamiający prawdziwy binarny `blocky` (`assert_cmd` + `predicates`, katalog `tests/` danego crate'a).
- Serwer web: testy HTTP i WebSocket przeciw prawdziwemu `blocky-server` oraz testy w headless Chrome (`chromiumoxide`).
- Desktop: testy UI bez ekranu (`#[gpui_kit::test]`, klikanie po id elementów) oraz test dymny prawdziwego `blocky-desktop --smoke-test`.
- Zmiana jest gotowa dopiero, gdy przechodzą:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Repozytorium

- Publiczne repo: https://github.com/mati9012/blocky
- Po każdej gotowej zmianie: commit i push na GitHub.
- CI (GitHub Actions) uruchamia fmt, clippy i testy na Linux, macOS i Windows.

## Struktura

```text
crates/core   modele domenowe, SQLite (~/.blocky/blocky.db), pliki, logi, procesy
apps/cli      binarny `blocky`
apps/server   panel web: biblioteka + binarny `blocky-server`, w CLI jako `blocky web` (axum, REST /api/v1, statyczne HTML/JS z apps/server/web)
apps/desktop  aplikacja desktop `blocky-desktop` (gpui-kit 1.0, wygląd Nest lub Bento, przełączany w Settings)
docs/spec.md  specyfikacja produktu
```

Nowe crate'y dodajemy dopiero, gdy są potrzebne, i po akceptacji użytkownika.
