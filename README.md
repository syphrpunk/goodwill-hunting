# goodwill-hunting

`sgw` is a tomorrow-ready ShopGoodwill extraction-and-storage MVP.

## MVP scope

- low-rate public listing search against the ShopGoodwill buyer API
- live item-detail retrieval plus persisted detail snapshots
- normalized SQLite storage for items, immutable observations, and bid-history snapshots
- scriptable CLI for `search`, `sync`, `detail`, `detail-sync`, `list`, `bid-history`, `bid-history-diff`, tracked category profile syncs, tracked profile review/diff commands, manual watchlists, and latest-detail computer spec extraction
- explicit future boundary for TUI, MCP, web, and authenticated favorites

## Install

```bash
cargo install --git https://github.com/syphrpunk/goodwill-hunting sgw-cli
# or from a local checkout
cargo install --path crates/sgw-cli
# or from a local checkout with the repo helper
just install
```

Once installed, run `sgw --help`.

## Current commands

```bash
cargo run -p sgw-cli --bin sgw -- search --query thinkpad
cargo run -p sgw-cli --bin sgw -- search --query thinkpad --closed-days-back 7
cargo run -p sgw-cli --bin sgw -- sync --query thinkpad --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- sync --query thinkpad --closed-days-back 7 --db ./sgw-comps.db
cargo run -p sgw-cli --bin sgw -- detail --item-id 271161878
cargo run -p sgw-cli --bin sgw -- detail-sync --item-id 271161878 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- bid-history --item-id 271161878 --limit 5 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- bid-history-diff --item-id 271161878 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-add-category --slug computers-electronics-new --label 'Computers & Electronics / Newly Listed' --category-id 7 --cat-ids '0,-1,7' --sort-column 1 --desc --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-list --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-sync --slug computers-electronics-new --pages 1 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-set-schedule --slug computers-electronics-new --every-hours 4 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-sync-due --pages 1 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-runs --slug computers-electronics-new --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-items --slug computers-electronics-new --keyword dell --limit 5 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-review --slug computers-electronics-new --keyword dell --limit 5 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- track-diff --slug computers-electronics-new --keyword dell --limit 20 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- watch-add --item-id 271987397 --notes 'possible daily driver' --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- watch-summary --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- watch-review --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- watch-detail-sync --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- watch-remove --item-id 271987397 --db ./sgw.db
cargo run -p sgw-cli --bin sgw -- list --db ./sgw.db
```

### Current search defaults

- includes pickup and shippable listings by default
- uses a bounded 30-second HTTP timeout
- supports closed-auction lookback via `--closed-days-back <N>` for comps-style harvesting
- supports direct item-detail retrieval via `--item-id <ID>`
- stores syncs atomically: `search_runs`, `items`, and `observations` commit together or roll back together
- `detail-sync` appends immutable snapshots to `item_detail_snapshots`
- `detail-sync` also persists normalized bid rows into `bid_history_entries`
- `bid-history` returns normalized rows from the latest stored detail snapshot
- `bid-history-diff` compares the latest two stored detail snapshots for one item
- `sync` reports **new items inserted** plus **observations recorded**
- `track-review` enriches latest tracked-profile rows with watch status and latest extracted specs for terminal/TUI review
- `watch-review` enriches watchlist rows with deltas, latest detail timestamp, and latest extracted specs for terminal/TUI review

## Live note from initial smoke test

The buyer API responded successfully to live `thinkpad` searches during bootstrap, but it returned 40 rows even when the CLI requested a smaller page size. Treat `page_size` as advisory until the API contract is mapped more deeply.

## Grounded implementation notes

This MVP is intentionally shaped around source-level observations from the reviewed ecosystem, not README marketing claims:

- multiple current repos independently implement `POST https://buyerapi.shopgoodwill.com/api/Search/ItemListing` with JSON request bodies and `searchResults.items` responses
- current repos also show authenticated favorites endpoints and Playwright/browser-session persistence patterns, but the first cut stays credential-free
- ShopGoodwill's public `robots.txt` advertises `Crawl-delay: 120`, so polling remains intentionally low-rate and user-controlled
- no WAF/proxy bypass, CAPTCHA bypass, or auto-bid behavior is in scope for the initial MVP

## Planned next layers

- `sgw-tui`: OpenTUI views over the same SQLite store
- `sgw-mcp`: read-only MCP tools for local data and watches
- `sgw-web`: private local dashboard
- auth assistant: explicit, opt-in token/session capture and rotation
