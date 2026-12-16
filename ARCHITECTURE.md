# Architecture

`windy-tui` is a single binary built on [ratatui](https://ratatui.rs) and Tokio.
There is no server, no database and no background daemon: it fetches, renders,
and exits.

## Layers

```
main.rs       terminal setup, event loop, --json path
  app.rs      all mutable state, keymap, fetch scheduling, cache hydration
  cli.rs      clap surface
  config.rs   TOML at the platform config dir
  cache.rs    JSON snapshots at the platform cache dir
  theme.rs    palette, truecolor/256/NO_COLOR, data ramps
  model.rs    domain types, unit conversion, WMO codes, moon phase
  net.rs      IPv4-only DNS resolver (see below)
  api/        one module per upstream service, serde structs, normalisation
  wind.rs     particle advection and bilinear sampling
  ui/         one renderer per view plus shared widgets
```

The dependency arrow only points downward: `ui` reads `app`, `app` owns `api`
and `model`, nothing in `ui` performs I/O.

## Event loop

`main` starts a multi-thread Tokio runtime, puts the terminal in raw mode and
alternate screen, then spawns a blocking input thread. That thread reads
crossterm events and forwards `Event::Key` over an unbounded channel; a Tokio
interval sends `Event::Tick` ten times a second. `App::handle` is the single
mutation point, so the render path is a pure function of `&App`.

```
input thread ──┐
               ├─► mpsc<Event> ─► App::handle ─► draw(frame, &app)
tick interval ─┘                        ▲
                                        │
              tokio::spawn(api.…) ─► Event::{Forecast,Air,…}
```

Fetches never block the loop. Each spawn captures the coordinates and a location
key; responses carry that key back and are dropped if the user has moved on in the
meantime, which makes rapid location changes race-free.

## Fetch lifecycle

- `refresh_all` spawns forecast, air quality, marine, alerts and grid requests in
  parallel, and additionally compare when that view is open.
- Everything is re-fetched every 10 minutes (`TTL_FORECAST`). Tick checks the
  deadline every 2 s rather than every frame.
- Failures increment a counter and set `next_fetch_at` to
  `40 s · 2^(failures-1)`, capped at 15 minutes. If a snapshot is on screen the
  status becomes `stale`; otherwise it is `error` with a retry time. The screen is
  never blanked.
- On startup, cached values are hydrated first so the first frame has content,
  then a refresh starts. `--offline` skips the network entirely.
- `--json` fetches once (forecast + air quality), serialises a snapshot and exits
  without touching the terminal.

The marine and alert requests are allowed to fail silently: they enrich the Air
and Now views but are never required.

## Data sources

| Module | Upstream | Notes |
| --- | --- | --- |
| `api/forecast.rs` | `api.open-meteo.com/v1/forecast` | current, 192 h hourly (7 days + 1 past day), 7 day daily, 2 h minutely_15 |
| `api/air.rs` | `air-quality-api.open-meteo.com` | European + US AQI, six pollutants, pollen |
| `api/marine.rs` | `marine-api.open-meteo.com` | wave height/period/direction, sea surface temperature |
| `api/geocode.rs` | `geocoding-api.open-meteo.com` + BigDataCloud | place search and reverse geocoding |
| `api/geoip.rs` | ipapi.co → ipwho.is → ip-api.com | first success wins |
| `api/alerts.rs` | `api.weather.gov` | US only; empty elsewhere by design |
| `api/forecast.rs::grid` | Open-Meteo multi-point | 25×13 wind + precipitation grid |

### The grid

`Api::grid` asks Open-Meteo for many coordinates in one request (chunks of 150 to
stay inside URL and response limits). The grid is 25 columns by 13 rows on a
0.12° lattice, with the longitude step divided by `cos(lat)` so cells stay roughly
square away from the equator. Wind vectors are converted from meteorological
"from" convention into `u`/`v`; precipitation is the sum of the next six hourly
values and then smoothed once with a 3×3 box filter. Both grids are stored in
`GridBundle` in the same cache entry.

## Rendering

`ui::render` splits the frame into a header (brand, place, local clock, status
dot), a tab strip and a footer of key hints, then dispatches to the active view.
Each view owns its layout and degrades at small sizes: panels drop optional rows,
then whole cards, and finally fall back to `ui::placeholder` copy that explains
what is missing and why.

Colour handling is centralised in `theme.rs`. Every colour goes through `rgb()`,
which either emits truecolor or quantises to the 6×6×6 cube when `COLORTERM` does
not advertise truecolor; `NO_COLOR` forces structure-only output. Data ramps
(temperature, wind, rain, AQI, UV) live next to the palette so the views never
pick raw colours.

### Wind map

`wind::WindField` samples the grid bilinearly with clamped edges. `Particles`
keeps a vector of positions in normalised map space, advances each with a
midpoint (RK2) step, and recycles particles that leave the box. `ui::wind` maps
particle positions to terminal cells, buckets them per cell, and draws the eight
braille dots; cell brightness comes from a short trail history. The simulation
steps only while the Wind view is visible.

## Persistence

- **Config** (`config.toml`): unit system, favorites (max 12, deduplicated by a
  rounded coordinate key), last location. Malformed files are ignored, never fatal.
- **Cache** (`*.json`): one file per dataset and location, named
  `{dataset}_{lat:.3}_{lon:.3}.json`, each holding a timestamp and the serialised
  payload. Reads never fail loudly; a corrupt entry is treated as a miss. The
  cache is an optimisation, never the source of truth.

## Network hardening

Some home routers silently drop AAAA queries. glibc's `getaddrinfo` then waits for
the full resolver timeout even though the A record arrived immediately, which
delays every request by tens of seconds. `net.rs` installs a hickory resolver over
the system nameservers with `Ipv4Only`, a 3 s timeout, two attempts and a small
cache. If the system configuration cannot be read, the client silently falls back
to the platform resolver.

## Testing

- Unit tests cover units and WMO mapping (`model`), colour quantisation (`theme`),
  the 3×5 font and meters (`ui::widgets`), particle bounds and bilinear sampling
  (`wind`), cache/config round trips, CLI parsing and response normalisation.
- `ui::tests` renders every view into a `TestBackend` at 110×34, at cramped sizes
  (60×18, 40×12, 20×8) and with no data at all. These run in CI where no TTY
  exists and catch layout panics, missing headers, and empty states.
- State-mutating tests inject a temporary cache directory and disable persistence
  via `App::with_state`, so they never touch the user's config.
- `cargo test preview -- --ignored --nocapture` prints every view for manual review.

There are no network tests: CI must pass offline, and upstream services should
never be a build dependency.
