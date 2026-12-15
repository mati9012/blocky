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
crates/core   modele domenowe i trait ServerRuntime
apps/cli      binarny `blocky`
docs/spec.md  specyfikacja produktu
```

Nowe crate'y dodajemy dopiero, gdy są potrzebne, i po akceptacji użytkownika.
