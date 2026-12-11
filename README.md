# goodwill-hunting

`sgw` collects public ShopGoodwill listings into a local SQLite store and gives you three ways
to read it: a scriptable CLI, a local HTML dashboard, and a terminal dashboard.

## What it does

- low-rate public listing search against the ShopGoodwill buyer API, including closed-auction
  lookback for sold comps
- live item-detail retrieval with immutable detail snapshots and normalized bid-history rows
- tracked search profiles: keyword or whole-category feeds, per-profile sort order, category
  scope, relevance mode, and a recurring schedule
- normalized SQLite storage for items, observations, search runs, detail snapshots, bid history,
  gallery images, watchlist, and ignore list
- attribute mining from titles and descriptions (GPU memory, RAM, storage, CPU, OS, camera
  megapixels/zoom, ports, condition, brand, model, labeled description fields)
- two local views over one shared read model: an HTML dashboard (`serve`/`report`) and a terminal
  dashboard (`sgw-tui`), plus an `item-review` drilldown for a single listing

## Requirements

Rust 1.85 or newer (the workspace uses edition 2024). No other services are needed — data lives
in a local SQLite file.

## Install

```bash
cargo install --git https://github.com/syphrpunk/goodwill-hunting --tag v0.1.0 sgw-cli
cargo install --git https://github.com/syphrpunk/goodwill-hunting --tag v0.1.0 sgw-tui
# or track the default branch instead of a tag
cargo install --git https://github.com/syphrpunk/goodwill-hunting sgw-cli
# or from a local checkout
cargo install --path crates/sgw-cli
cargo install --path crates/sgw-tui
# or use the repo helpers
just install
```

## Commands

### Collection

```bash
sgw search --query thinkpad                       # one page of live results, printed as JSON
sgw search --query thinkpad --closed-days-back 7  # closed auctions for comps
sgw sync --query thinkpad --db ./sgw.db           # persist one ad-hoc search page
sgw detail --item-id 271161878                    # one live detail payload
sgw detail-sync --item-id 271161878 --db ./sgw.db # persist a detail snapshot
sgw detail-specs --item-id 271161878 --db ./sgw.db
```

### Tracked profiles

```bash
sgw track-add-category --slug gpu --label 'GPU' --query GPU \
  --category-id 0 --cat-ids '' --sort-column 1 --db ./sgw.db
sgw track-list --db ./sgw.db
sgw track-sync --slug gpu --pages 3 --db ./sgw.db
sgw track-sync-due --pages 3 --db ./sgw.db
sgw track-runs --slug gpu --db ./sgw.db
sgw track-items --slug gpu --keyword 3090 --limit 10 --db ./sgw.db
sgw track-review --slug gpu --keyword 3090 --limit 10 --db ./sgw.db
sgw track-diff --slug gpu --db ./sgw.db
sgw track-set-sort --slug gpu --sort-column 1 --db ./sgw.db
sgw track-set-category --slug canon --category-id 170 --cat-ids 170 --db ./sgw.db
sgw track-set-relevance --slug ring-camera --mode any --db ./sgw.db
sgw track-set-schedule --slug gpu --every-hours 6 --db ./sgw.db
sgw track-detail-sync --slug gpu --limit 40 --delay-ms 1500 --db ./sgw.db
```

### Item drilldown and history

```bash
sgw item-review --item-id 286696343 --db ./sgw.db   # state, description, specs, gallery, bids, flags
sgw bid-history --item-id 271161878 --limit 5 --db ./sgw.db
sgw bid-history-diff --item-id 271161878 --db ./sgw.db
sgw list --db ./sgw.db
```

### Watchlist and ignore list

```bash
sgw watch-add --item-id 271987397 --notes 'possible daily driver' --db ./sgw.db
sgw watch-list --db ./sgw.db
sgw watch-summary --db ./sgw.db
sgw watch-review --db ./sgw.db
sgw watch-detail-sync --db ./sgw.db
sgw watch-remove --item-id 271987397 --db ./sgw.db
sgw ignore-add --item-id 286481187 --reason 'no HDMI' --db ./sgw.db
sgw ignore-list --db ./sgw.db
sgw ignore-remove --item-id 286481187 --db ./sgw.db
```

### Views

```bash
sgw dashboard --limit 200 --db ./sgw.db                  # the shared read model as JSON
sgw report --out ./sgw-dashboard.html --db ./sgw.db      # static self-contained HTML
sgw serve --port 8787 --open --db ./sgw.db               # live HTML dashboard, loopback only
sgw-tui --db ./sgw.db                                    # terminal dashboard
```

`just` wraps the common paths: `just sgw …`, `just sync-due`, `just details`, `just serve`,
`just report`, `just tui`, `just test`, `just fmt`, `just install`.

## Storage

One SQLite file (`sgw.db` by default), WAL mode with a busy timeout so the TUI's worker threads
and the HTML server can share it.

| table | holds |
| --- | --- |
| `tracked_search_profiles` | keyword/category feeds: search text, category scope, sort, page size, relevance mode, schedule |
| `items` | current best-known state per item |
| `observations` | immutable per-run price/bid snapshots |
| `search_runs` | one row per collected page, tagged with `profile_id` and a `batch` id |
| `item_detail_snapshots` | immutable detail fetches (description, seller, prices) |
| `bid_history_entries` | normalized bid rows attached to a snapshot |
| `item_images` | ordered gallery URLs per item |
| `watchlist_entries` | manual watchlist with notes |
| `ignored_items` | "never show me this again" list with optional reason |

## Collection behaviour

- **Pages.** `track-sync`/`track-sync-due` fetch 3 pages by default (120 rows); a single page
  misses most inventory.
- **Batches.** Every page of one sync shares a `batch` id, so a pass reads as one unit while a
  later sync — even seconds later, e.g. after changing a category — replaces the view instead of
  merging with the previous one.
- **Sort order.** `sortColumn=1` ascending is ShopGoodwill's "ending soonest" and is what
  surfaces live auctions; the same column descending returns buy-it-now stock with far-future
  end dates. Profiles default to ascending; `track-set-sort --desc` flips it.
- **Listing types.** `0` auction, `1` buy it now (fixed price), `2` auction with a buy-now
  option. Fixed-price rows show `BUY NOW` instead of a countdown and can be filtered out.
- **Category scope.** `--cat-ids` must be the bare category id (`170`); the API silently ignores
  values like `0,-1,170` and returns every category.
- **Relevance.** `all` (default) requires every search-text token in the title; `any` accepts one
  token, which suits `ring camera` where titles say `Spotlight Cam`. The buyer API also returns
  loose substring hits, so `AMD` matches `C**amd**en` handbags — hence the per-row
  `matches_keyword` flag and the keyword-match filter in both views.
- **Rate.** Requests are spaced deliberately (`track-detail-sync --delay-ms`, default 1.5s) and
  collection is user-triggered. Nothing runs on a timer unless you wire one (`launchd`,
  `systemd`, `cron`, or a loop calling `just sync-due`).

## Attribute mining

Descriptions only exist once a detail snapshot is stored (`track-detail-sync`, `detail-sync`,
`watch-detail-sync`, or the TUI's `d`). `ItemSpecs` mines each item's title plus description into
display-ready chips:

- typed values: `VRAM`, `RAM` (+ `DDR4`/`GDDR6` kind), `Storage`, `CPU`, `OS`, `Form`, `Sensor`
  (MP), `Zoom`, `Res`
- every bare size token (`2 GB`, `512GB`, `1 TB`) as a `Size` chip
- labeled description fields (`Memory Size`, `Type`, `Interface`, `Model`, `Dimensions`,
  `Weight`, …), cut at the next label so runs stay readable
- context: `Brand`, `Model`, `Ports` (`HDMI · DisplayPort · DVI`), `Condition` (`Untested`,
  `For parts`, `As-is`, `Tested working`)

On graphics cards, `2GB DDR3` is reported as VRAM rather than system memory. Rows without a
detail snapshot mine the title only and are flagged `t` in the TUI.

## HTML dashboard

`just serve --open` (loopback only) or `just report` for a static file.

![sgw HTML dashboard showing tracked GPU listings with mined spec chips](docs/dashboard.jpg)

- keyword tabs with counts, filter box (`/`), sort (ending soonest, biggest price move, price,
  bids, newest), and toggles for keyword match, new-this-run, watched, ignored, auctions only
- cards with image, price/minimum/buy-now, bids, shipping, seller, category, end time and live
  countdown, `NEW` badge, price delta vs the previous run, and mined spec chips
- galleries: `‹ ›` arrows and an `n/m` counter on the card; clicking an image opens a full-size
  modal with arrows, `←`/`→`, `esc`, and an `open listing ↗` link
- `★` watches and `⊘` ignores through the same tables the CLI uses, with optimistic state and
  toasts; `Watchlist` and `Ignored` tabs manage both lists
- deep links: `/#gpu` selects a keyword tab, `/?image=<item_id>&i=<index>` opens a gallery
- auto-refresh is one self-scheduling 60s loop, paused while the modal is open or the tab is
  hidden, and skipped when the payload is unchanged

## Terminal dashboard

`just tui` (or `sgw-tui --db ./sgw.db`).

```
 sgw goodwill hunting  1300 items · 17 watched · last sync 42m ago  loaded
 AMD 88  Apple TV 120  Atomos 2  Blackmagic 1  Bulk Cameras 59  Bulk Computers & Electronics 120  Canon 120  GPU 26  Kasa 5  12›

┌ AMD · 88 rows (keyword match) ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  ends         price      bids ship    title                                                             specs                          flags       │
│▶ 1h 40m 26s   $16.99     2    $0.00   Dell Inspiron 3505 Laptop AMD Athlon Silver 3…                    RAM 4 GB DDR4 · Storage 128 …  NEW         │
│  1h 55m 26s   $14.00     2    $0.00   HP 14-dk0002dx 14" Laptop AMD A9-9425 4GB RAM…                    RAM 4 GB · Form Laptop         NEW         │
│  2h 6m 26s    $83.17     5    $0.00   Dell Inspiron 15 3535 15.6" Laptop AMD Ryzen …                    Form Laptop · Condition As-is  NEW         │
│  2h 13m 26s   $300.00    13   $0.00   Lenovo IdeaPad 5 2-in-1 14AHP9 14" AMD Ryzen …                    RAM 16 GB · CPU AMD Ryzen 7 …  NEW         │
│  2h 59m 26s   $9.99      0    $0.00   Acer Aspire Laptop (5250), AMD E-450 APU 1650…                    RAM 4 GB · Storage 750 GB HDD  NEW         │
│  3h 3m 26s    $89.00     9    $0.00   HP 15-fc0093dx Laptop AMD Ryzen 5 7520U 16GB …                    RAM 16 GB · CPU AMD Ryzen 5 …  NEW         │
│  3h 4m 26s    $16.99     0    $0.00   Acer Aspire 5050 Laptop AMD Turion 64 X2 Vist…                    Form Laptop · Brand AMD        NEW         │
│  3h 7m 26s    $16.99     0    $0.00   Acer Laptop Black Brushed Finish AMD Processo…                    Form Laptop · Condition Used   NEW         │
│  3h 9m 26s    $16.00     4    $0.00   HP Pavilion Notebook PC Laptop, AMD A9-9410 R…                    VRAM 4 GB · OS Ubuntu          NEW         │
│  3h 9m 26s    $12.00     3    $0.00   HP Pavilion g7 Notebook PC Laptop, AMD A8-450…                    RAM 8 GB · Storage 750 GB HDD  NEW         │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
┌ selected ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│Dell Inspiron 3505 Laptop AMD Athlon Silver 3050U 128GB                                                                                             │
│id 286410641   price $16.99   min $17.99   buy now $0.00   bids 2   ship $0.00                                                                      │
│ends 2026-12-11T16:41:00  (1h 40m 26s)   seller 43   category Laptops                                                                               │
│first seen 2026-12-11 21:05   observed 2026-12-11 21:05   detail 2026-12-11 21:11                                                                   │
│specs RAM 4 GB DDR4  Storage 128 GB NVME  OS Linux  Form Laptop  Condition Untested  Brand Dell  Model Inspiron 3505  Size 128 GB  Size 4 GB  Ports │
│HDMI · NVMe · SD Card                                                                                                                               │
│listing auction   images 7   keywords -   url https://shopgoodwill.com/item/286410641                                                               │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Keys: `tab`/`h`/`l` switch keyword tabs, `j`/`k` move, `g`/`G` jump, `w` watch/unwatch, `i`
ignore/restore, `o` show ignored inline, `s` sync current keyword, `d` refresh detail for the
selected item, `D` run due profiles, `b` toggle the bid-history pane, `p` profile list
(`j`/`k` + `enter` to open), `r` reload, `f` keyword-match filter, `q` quit.

The item table shows countdowns (seconds under 24h), a spec summary, and `NEW` / `★` / `⊘` /
`BIN` / off-keyword / title-only flags. The selection pane shows listing type, gallery size, the
keywords that surfaced the item, specs, first-seen time, and the canonical URL. Network actions
run on a worker thread with their own store connection; the UI thread reloads afterwards.
`--snapshot` renders one headless frame.

## Boundaries

- loopback only for the HTML server; no auth layer, no remote exposure
- no bidding, sniping, or automated purchase
- no WAF/proxy evasion, CAPTCHA bypass, or private bidder identity
- no credential storage: the buyer API endpoints used here need no login

## Disclaimer

Not affiliated with, endorsed by, or supported by ShopGoodwill. This is a personal research
tool: it reads public listing data at a deliberately low rate and never bids, buys, or bypasses
access controls. Run it for your own use, at a rate the site can tolerate, and in line with
ShopGoodwill's terms of service.

## Development

```bash
just test    # cargo test (46 unit tests over the store, mining, and dashboard models)
just fmt     # cargo fmt --all
```

`docs/architecture.md` covers the schema, read models, and collection semantics in detail.
