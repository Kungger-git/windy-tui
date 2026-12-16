# AGENTS.md

Notes for anyone (human or agent) changing this repository.

## Ground rules

- Keep the binary dependency-light. New crates need a sentence in the PR/commit
  explaining why the standard library or an existing dependency is not enough.
- No new network calls in tests. CI runs offline; upstream services must never be
  a build or test dependency.
- The UI must never panic or blank out. Every view needs an empty state, and every
  layout must survive a 20×8 terminal.
- All user-visible failures degrade: keep cached data on screen, mark it stale,
  and back off. Do not show a stack trace in the alternate screen.
- Never write to the user's real config or cache from tests. Use
  `App::with_state(..., persist: false)` and `Cache::with_dir(temp)`.
- Units: store and transport Celsius, km/h, millimetres and hPa. Convert only at
  the edge (`Units::*` methods in `model.rs`).

## Commands

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --offline            # no network, renders from cache
cargo test preview -- --ignored --nocapture   # print every view
```

CI (`.github/workflows/ci.yml`) runs exactly the first three on every push and PR.
A change that only works interactively is not finished.

## Layout

| Path | Owns |
| --- | --- |
| `src/main.rs` | terminal lifecycle, Tokio runtime, event channel, `--json` |
| `src/app.rs` | all mutable state, keymap, fetch scheduling, cache hydration |
| `src/model.rs` | domain types, unit conversion, WMO codes, moon phase |
| `src/api/*.rs` | one upstream per module: request, serde structs, normalisation |
| `src/ui/*.rs` | one view per module; shared primitives in `widgets.rs` |
| `src/theme.rs` | palette and data ramps; the only place colours are chosen |
| `src/wind.rs` | grid sampling and particle advection |
| `src/net.rs` | IPv4-only DNS resolver |
| `src/cache.rs`, `src/config.rs` | persistence |

Rules of thumb:

- `ui` never performs I/O and never mutates `App`.
- Async work is spawned from `app.rs`, and every response carries a location key
  that must be compared before the result is stored.
- Add a view by extending `View`, adding a renderer, a tab label and a
  `ui::tests` case. The test enumerates `View::ALL`, so it will fail until the
  renderer exists.
- Keep renderers working at any width: compute flexible columns from
  `inner.width`, never hardcode terminal sizes.

## Style

- `rustfmt` defaults; continue the existing comment voice (explain *why*).
- Prefer small pure helpers with unit tests over inline arithmetic in renderers.
- Comments and docs in English, sentence case, no emoji in code or logs.
- Errors: `thiserror` in `api`, `anyhow` at the binary edge. Never `unwrap()` on
  network or filesystem results outside tests.

## Colour and glyphs

- Use `theme::*` helpers, not raw `Color::` values.
- Ramps live in `theme.rs` and must be legible in both truecolor and 256-colour
  modes.
- Wide/ambiguous glyphs (weather emoji, arrows) can shift a row by one cell in
  some terminals. Avoid depending on their exact width for alignment; pad with
  spaces computed from flex columns.

## Commits

Conventional prefixes (`feat:`, `fix:`, `docs:`, `test:`, `chore:`), imperative
subject under 72 characters, body explaining the user-visible reason when it is
not obvious. Do not commit `target/`, editor files, or secrets.

## Data and licensing

Open-Meteo data is CC BY 4.0; keep the attribution in the README if new views use
it. Alerts come from NWS and are US-only. Do not scrape windy.com: it is a design
reference, not a data source.
