# windy-tui

A small, fast weather app for your terminal, styled after [windy.com](https://www.windy.com):
navy sky, cyan-to-magenta accents, animated wind particles, and a week of
forecast you can read without leaving the keyboard.

```
◆ windytui   ·  14.60, 121.00   Wed 06:24                                                              ● live
 1 Now   2 Hourly   3 7-Day   4 Wind   5 Rain   6 Air   7 Compare
──────────────────────────────────────────────────────────────────────────────────────────────────────────────
 !  Wind Advisory · Moderate  gusts to 55 km/h
╭ now ─────────────────────────────────────╮╭ wind ─────────────────────────╮╭ humidity ─────────────────────╮
│☁  Partly cloudy                          ││                               ││                               │
│Wed 06:24 local                           ││                               ││                               │
│██████ ██████ ██████                      ││12 km/h                        ││71%                            │
│    ██ ██  ██ ██  ██                      ││← E · gusts 24                 ││dew 18°                        │
│██████ ██████ ██████                      ││                               ││                               │
│██         ██                             │╰───────────────────────────────╯╰───────────────────────────────╯
│██████ ██████                             │╭ pressure ─────────────────────╮╭ uv index ─────────────────────╮
│                                          ││                               ││                               │
│                                          ││                               ││                               │
│                                          ││1011 hPa                       ││3.0                            │
│                                          ││sea level                      ││moderate                       │
│                                          ││                               ││                               │
│                                          │╰───────────────────────────────╯╰───────────────────────────────╯
│                                          │╭ cloud ────────────────────────╮╭ visibility ───────────────────╮
│                                          ││                               ││                               │
│                                          ││                               ││                               │
│                                          ││40%                            ││12 km                          │
│feels 33°   high 31°  low 24°             ││partly cloudy                  ││horizontal                     │
│← E  12 km/h  gusts 24 km/h               ││                               ││                               │
╰──────────────────────────────────────────╯╰───────────────────────────────╯╰───────────────────────────────╯
╭ temperature · next 24 h ─────────────────────────────────────╮╭ rain · next 2 h ───────────────────────────╮
│now     +6h     +12h     +18h                                 ││8 slots · 15 min                            │
│██▆▂              ▃▆██▆▄                                      ││ ▁▂▃▄▅▆▇                                    │
│████▆▂          ▂▇██████                                      ││                                            │
│██████▅       ▁▅████████                                      ││                                            │
│████████▄▁  ▁▅██████████                                      ││                                            │
│lo 18°   hi 30°                                               ││max 84%   total 0.9 mm                      │
╰──────────────────────────────────────────────────────────────╯╰────────────────────────────────────────────╯
```

## What it does

- **Now** — hero temperature, feels-like, high/low, wind, humidity, pressure, UV,
  cloud cover, visibility, a 24-hour temperature curve and a two-hour rain nowcast.
- **Hourly** — a week of scrollable hours (plus the last day for context) with sky, temperature, rain probability and
  amount, wind, UV and humidity. `j`/`k`, `PgUp`/`PgDn`, `g`/`G` to move around.
- **7-Day** — a week of temperature envelopes against a common scale, rain
  chance, dominant wind and UV.
- **Wind** — animated particle map on a braille canvas (RK2 advection), with the
  prevailing direction, peak speed and grid metadata alongside.
- **Rain** — a gridded six-hour precipitation heat map, smoothed once, with peak
  chance and totals.
- **Air** — European and US AQI, PM2.5/PM10/O₃/NO₂/CO/SO₂ meters, pollen where the
  model provides it, sunset and moon phase.
- **Compare** — your location plus up to five saved places side by side, with
  temperature, wind, today's high/low and rain chance.
- **Alerts** — a banner when a weather service reports an active alert for your
  coordinates (currently NWS, i.e. US locations only).
- **Search** — `/` opens fuzzy place search via Open-Meteo geocoding.
- **Units** — metric by default, `u` flips to imperial and remembers the choice.
- **Graceful offline** — the last snapshot is cached; a failed refresh keeps the
  screen populated and shows a `stale` badge with exponential backoff.
- **Headless** — `--json` prints one snapshot and exits, for scripts and status bars.

## Install

From source (Rust 1.85+, edition 2024):

```sh
cargo install --git https://github.com/Kungger-git/windy-tui
```

Or build the checkout:

```sh
git clone https://github.com/Kungger-git/windy-tui
cd windy-tui
cargo build --release      # target/release/windy-tui
```

Release archives for Linux (musl), macOS (Intel and Apple silicon) and Windows are
attached to every `v*` tag.

## Usage

```sh
windy-tui                      # current location, detected from your IP
windy-tui --city Manila        # start somewhere specific
windy-tui --lat 14.6 --lon 121 --view wind
windy-tui --json --lat 14.6 --lon 121    # one JSON snapshot, no TUI
windy-tui --offline            # never touch the network
```

| Flag | Meaning |
| --- | --- |
| `--lat DEG` / `--lon DEG` | Use these coordinates instead of IP geolocation. |
| `--city NAME` | Resolve a place name on startup. |
| `--view VIEW` | Start on `current`, `hourly`, `daily`, `wind`, `rain`, `air` or `compare`. |
| `--units SYSTEM` | `metric` or `imperial` for this run. |
| `--json` | Fetch once, print a JSON snapshot, exit. |
| `--offline` | Serve only what is cached. |

### Keys

| Key | Action |
| --- | --- |
| `1`–`7` | Jump to a view |
| `Tab` / `Shift-Tab` | Next / previous view |
| `h` `l` / `←` `→` | Previous / next view (or hour-by-hour on Hourly) |
| `j` `k` / `↓` `↑` | Move the selection on Hourly and Compare |
| `PgDn` / `PgUp`, `g` / `G` | Jump eight rows / to the ends |
| `Enter` | Open the selected place on Compare |
| `/` | Search for a place |
| `f` / `x` | Save the current place to favorites / remove the selected one |
| `u` | Toggle metric ↔ imperial |
| `r` | Refresh now |
| `c` | Jump to Compare |
| `?` | Help |
| `q`, `Ctrl-C` | Quit |

## Data

Everything comes from free, keyless services:

- [Open-Meteo](https://open-meteo.com) — forecast, hourly/daily/minutely_15, air
  quality (CAMS), marine, and geocoding. Data licensed CC BY 4.0.
- [BigDataCloud](https://www.bigdatacloud.net) — reverse geocoding for coordinates
  without a name.
- [ipapi.co](https://ipapi.co), [ipwho.is](https://ipwho.is), and
  [ip-api.com](http://ip-api.com) — IP geolocation, tried in order.
- [National Weather Service](https://www.weather.gov/documentation/services-web-api) —
  active alerts for US points only. Outside the US the banner stays empty.

No API keys, no accounts, no telemetry. Your coordinates go to those services only.

State lives in the platform config and cache directories, namespaced
`dev.kungger.windy-tui`:

- Linux: `~/.config/windy-tui/config.toml`, `~/.cache/windy-tui/*.json`
- macOS: `~/Library/Application Support/dev.kungger.windy-tui/…`
- Windows: `%APPDATA%\kungger\windy-tui\…`

Delete the cache directory at any time; delete the config to forget favorites and
units.

## Design notes

The palette is Windy's: deep navy `#0B1B2B`, cyan `#4FD1E0`, magenta `#FF6FB5`,
with amber, teal, lime and violet used only for data. Truecolor is used when
`COLORTERM` advertises it, otherwise everything is quantised to the 256-colour
palette, and `NO_COLOR` falls back to structure-only rendering.

The wind map samples a 25×13 Open-Meteo grid (0.12°, longitude step scaled by
`1/cos(lat)`), then advects a few hundred particles with a midpoint integrator and
draws trails into a braille canvas at ~10 fps. Grid failures are silent: the map is
decoration, never the only content.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the module map and [ROADMAP.md](ROADMAP.md)
for what is deliberately missing.

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --offline          # renders from cache, no network needed
```

Rendering is covered by `TestBackend` snapshot tests for every view at normal and
cramped sizes, so a change that breaks a layout fails `cargo test` even on a
machine with no TTY. `cargo test preview -- --ignored --nocapture` prints every
view for eyeballing.

## Limitations

- Alerts are US-only because Open-Meteo has no alerts endpoint; elsewhere the
  feature is simply quiet.
- Nowcast (`minutely_15`) is only available in parts of Europe and North America;
  other places see "no nowcast for this place".
- Pollen is seasonal and region-dependent.
- Rain map is an hourly-precipitation grid, not radar.

## License

MIT — see [LICENSE](LICENSE). Weather data remains under the terms of the
providers above.
