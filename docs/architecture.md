# goodwill-hunting architecture

## Purpose

A private, lawful personal ShopGoodwill workbench: collect public listings at a low rate, store
them locally, mine what the listings actually contain, and review them without leaving the
terminal or the local browser tab.

Three surfaces read one shared data layer:

- `sgw` — scriptable CLI
- `sgw serve` / `sgw report` — local HTML dashboard
- `sgw-tui` — terminal dashboard

## Crates

| crate | role |
| --- | --- |
| `sgw-core` | API client, normalization, SQLite store, read models, spec mining |
| `sgw-cli` | `sgw` binary: collection, profile management, review output, HTML dashboard + server |
| `sgw-tui` | `sgw-tui` binary: terminal dashboard over `sgw-core` only |

No presentation layer opens its own SQL path or re-normalizes data; the HTML server and the TUI
both consume `sgw_core::Dashboard` (plus `item_review_detail` for drilldowns).

## Network

- `POST https://buyerapi.shopgoodwill.com/api/Search/ItemListing` — listing search, JSON body
  mirroring the site's own request
- `GET  https://buyerapi.shopgoodwill.com/api/ItemDetail/GetItemDetailModelByItemId/{id}` —
  detail payload

Blocking `reqwest` client, 30s timeout, descriptive user agent. Requests are spaced by the
caller (`--delay-ms`, default 1.5s for detail collection) and only run when a user triggers them.

## Data model

### `tracked_search_profiles`
A durable feed definition.

- `id`, `slug` (unique), `label`
- `search_text` (empty for whole-category feeds)
- `category_id`, `cat_ids` (bare category id; the API ignores `0,-1,<id>`)
- `sort_column`, `sort_descending` (`sortColumn=1` ascending = ending soonest)
- `page_size`, `use_buyer_prefs`, `search_closed_auctions`, `closed_days_back`
- `enabled`, `relevance_mode` (`all` | `any`), `schedule_every_hours`, `last_run_at`
- `created_at`, `updated_at`

### `items`
Current best-known state per item: title, seller, category, price/minimum/buy-now, bids,
shipping, image, listing type, end time, raw JSON, `updated_at`.

### `observations`
Immutable per-run snapshots: `run_id`, `search_text`, `item_id`, `observed_at`, price, bids,
end time, raw JSON.

### `search_runs`
One row per collected page: `profile_id`, `batch`, `search_text`, `page`, `page_size`,
`result_count`, `started_at`, `completed_at`.

### `item_detail_snapshots`
Immutable detail fetches: title, description, prices, bids, shipping, seller company, end time,
image field, raw JSON.

### `bid_history_entries`
Normalized bid rows attached to a snapshot: amount, bidder alias, bid time, quantity, buy-now
flag, ordinal.

### `item_images`
Ordered gallery per item: `(item_id, ordinal)` → `url`. Search results seed ordinal 0; a detail
fetch replaces the gallery with every composed URL (`imageServer` + each `;`-separated
`imageUrlString` entry). A later search resync never shrinks an existing gallery.

### `watchlist_entries` / `ignored_items`
Manual curation. The two are mutually exclusive: watching clears an ignore and vice versa.
`ignored_items` carries an optional `reason`.

## Collection passes

A page is not a collection pass. `track-sync --pages 3` writes three `search_runs` rows and stamps
all of them with one `batch` id:

- `run_batches(profile_id)` groups runs by batch id, newest first; rows written before the column
  existed fall back to a 900s proximity window
- profile views (`latest_profile_items`, `latest_profile_item_ids`, `dashboard`, diffs) read the
  newest batch, deduplicated with `MAX(observations.id) GROUP BY item_id`
- diffs compare the two newest batches

Without this, a multi-page sync displayed only its last page, and a sync run shortly after
another (for example right after changing a category) merged old and new results into one view.

## Listing types and end times

`listing_type` is carried onto rows: `0` auction, `1` buy it now (fixed price — the source of
far-future "ending" dates), `2` auction with a buy-now option. `fixed_price` drives the countdown
substitution and the auctions-only filter.

`endTime` from the API is naive Pacific local time. `parse_sgw_end_time` resolves it through real
DST rules (second Sunday in March → first Sunday in November) into `end_epoch_ms`, so countdowns
are correct rather than off by an hour or a day.

## Read models

### `Dashboard`
`Store::dashboard(limit)` assembles one payload for every view:

- `profiles`: slug, label, search text, relevance mode, schedule, last run, latest batch, row count
- `rows`: per item in each profile's newest batch, ordered by auction end time — title, gallery
  (`image_urls`), prices, bids, shipping, category, seller, listing type, `end_time` +
  `end_epoch_ms`, first-observed/observed timestamps, previous-run price/bid values,
  `matches_keyword`, watch/ignore state, detail timestamp, and mined `specs`
- `watchlist`, `ignored`: the curated lists with enough context to render and restore

### `ItemReviewDetail`
`Store::item_review_detail(item_id)` is the single-item drilldown used by `sgw item-review` and the
TUI: current state, newest detail snapshot (description, seller), gallery, mined specs, latest bid
history plus the latest-two-snapshot diff, watch/ignore state, and the tracked profiles that
surfaced the item.

### Reviews and diffs
`latest_profile_review`, `watchlist_review`, `latest_profile_diff`, `latest_bid_history`,
`latest_bid_history_diff`, `latest_computer_specs` provide the tabular shapes used by the CLI
review commands and the TUI.

## Attribute mining

`ItemSpecs::mine(title, description, keyWords, partNumber)` extracts, from free text only (the API
exposes no structured spec fields):

- typed values: `vram_gb`, `memory_gb`/`memory_kind`, `storage_gb`/`storage_kind`, `cpu_model`,
  `os`, `form_factor`, `megapixels`, `optical_zoom`, `resolution`
- `brand`, `model`, `connectivity`, `condition`, `part_number`
- every bare capacity token (`2 GB`, `512GB`, `1 TB`)
- labeled `Label: value` pairs from the description, cut at the next label or sentence boundary
- display-ready `chips` in priority order, deduplicated by capacity

GPU titles disambiguate `2GB DDR3` as VRAM rather than system RAM. Mining runs behind a regex
cache and a content-keyed memo because the HTML server re-mines on every request. Rows without a
detail snapshot mine the title only (`description_available: false`).

## Views

### HTML (`sgw report`, `sgw serve`)

`report` writes a self-contained file (inline CSS/JS, embedded JSON payload). `serve` binds
loopback only and re-renders per request:

- `GET /` dashboard page, `GET /api/data` the same payload as JSON
- `POST /api/watch`, `POST /api/ignore` — the only mutating routes, going through the same store
  methods as the CLI; failures always return JSON instead of dropping the connection
- galleries page in place per card and in a full-size modal from one shared gallery map, so
  `/?image=<id>&i=<n>` deep-links work
- one self-scheduling refresh loop owns updates (a timer installed per render used to multiply
  into a refresh storm); `refresh()` short-circuits on an identical payload and `body[data-renders]`
  exposes the render count for regression checks

### Terminal (`sgw-tui`)

Reads the same payload. Tabs switch keyword feeds, the table shows countdowns (seconds under 24h),
spec summaries and flags, and the selection pane shows listing type, gallery size, surfacing
keywords, specs, first-seen time, and the item URL. A bid-history pane (`b`) renders the selected
item's normalized bids plus the snapshot diff; `p` opens a profile list with schedule, last run,
row count, and relevance mode.

Writes are limited to deliberate actions: watchlist toggle (`w`), ignore toggle (`i`), sync the
current keyword (`s`), refresh detail for the selected item (`d`), and run due profiles (`D`).
Each network action runs on a worker thread with its own store connection (WAL + busy timeout) and
reports a status line; the UI thread reloads afterwards.

## Boundaries

- loopback-only server, no auth layer, no remote exposure
- no bidding, sniping, or automated purchase
- no WAF/proxy evasion, CAPTCHA bypass, or private bidder identity
- no credential storage; the endpoints used require no login

## Testing

`cargo test` covers the store, sync atomicity, batching, mining, dashboard/review models, watch and
ignore semantics, image composition, and Pacific-time handling. `sgw-tui --snapshot` renders one
frame headlessly for quick checks.
