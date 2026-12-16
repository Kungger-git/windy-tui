# Roadmap

The app is intentionally small. This file records what exists, what is next, and
what is deliberately out of scope, so future work does not drift.

## Shipped (v0.1)

- [x] IP geolocation with three providers and fallback, plus `--city` search
- [x] Current, Hourly, 7-Day, Wind, Rain, Air and Compare views
- [x] Animated braille wind map (RK2 particles) and six-hour precipitation grid
- [x] Air quality, marine, pollen, sunset and moon phase
- [x] NWS alert banner for US locations
- [x] Metric/imperial toggle persisted in config, favorites list
- [x] Offline-first cache, stale badge, exponential backoff
- [x] `--json` snapshot mode, `--offline`, `--view`, `--lat/--lon`
- [x] Truecolor with 256-colour and `NO_COLOR` fallbacks
- [x] Render tests for every view at multiple sizes

## Next

- [ ] **Radar/nowcast tiles.** Open-Meteo has no radar imagery. A half-block
      canvas from a third-party free tile source is possible, but it needs a
      licence that allows anonymous use; until then the rain grid stays.
- [ ] **Alerts outside the US.** Open-Meteo has no alerts endpoint. MeteoAlarm
      (EUMETNET) publishes CAP/Atom feeds; a best-effort parser per country would
      be the way in. Keep the "quiet when unknown" behaviour.
- [ ] **Configurable views.** Let the footer show only the views a user cares
      about, or reorder tabs.
- [ ] **Timeline scrubbing.** A time cursor on the Wind and Rain maps that steps
      through hourly layers instead of showing a single snapshot.
- [ ] **Historical comparison.** "Warmer than yesterday at this hour" using the
      past day we already fetch.
- [ ] **Proper wide-glyph handling.** Weather emoji are East-Asian-ambiguous, so
      column alignment shifts by one cell in terminals that render them wide.
      Detect and pad accordingly, or offer an ASCII icon set.

## Ideas under consideration

- Sparkline history persisted across runs, so the app can draw a 24-hour line on
  first launch instead of waiting for a refresh.
- A `--once` mode that prints a single formatted line for tmux status bars.
- Keyboard-driven location cycling through favorites (`[` / `]`).
- Optional hourly table columns configured from `config.toml`.

## Out of scope

- Accounts, sync, or any server component. The binary talks to public APIs only.
- Radar animation at video rates: terminal bandwidth and battery make this a poor
  trade.
- Reimplementing windy.com's full map. This is a weather reader with a wind
  sketch, not a GIS.
- Shipping an API key. Every provider used here is keyless on purpose.
