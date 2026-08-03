# slop-god-willing architecture

## Repository goal

A private, lawful personal ShopGoodwill workbench with:

1. **extraction** of public listing search results
2. **storage** of normalized items plus immutable observations
3. **local views** for searches, watched items, outbid/change signals, and later sales comps

## Evidence that drove the MVP boundary

- `pearl-diver` and `gw-bot` both use `POST /api/Search/ItemListing` and consume `searchResults.items`; that is the cleanest current extraction spine.
- `sgwnotify` shows a bearer-token favorites endpoint and pragmatic retry classification, but no refresh flow; token handling should therefore stay a later, explicit subsystem.
- `shopgoodwill-watchlist` proves persisted browser sessions and manual-CAPTCHA login as a viable attended fallback, but not something tomorrow's MVP needs.
- `gw-bot` and `shopgoodwill-ical` validate SQLite/stateful reminders and user-controlled delivery patterns.
- Several repos are unlicensed, GPL-only, or outright unsafe. This repo is a clean-room reimplementation.

## Tomorrow-ready vertical slice

- input: search text + paging controls, including `--closed-days-back` for recent sold comps
- network: bounded POSTs to `Search/ItemListing` with a 30-second timeout
- normalize: canonical item model plus fetch timestamp
- persist: SQLite `items`, `observations`, `search_runs` in one atomic transaction per sync
- output: CLI table/JSON listing and local DB file
- exploratory comp support: optional closed-auction search mode via the same endpoint

## Data model

### `items`
Current best-known item state keyed by ShopGoodwill item ID.

- `item_id` INTEGER PRIMARY KEY
- `title` TEXT NOT NULL
- `seller_id` INTEGER NULL
- `category_name` TEXT NULL
- `current_price` REAL NULL
- `minimum_bid` REAL NULL
- `buy_now_price` REAL NULL
- `num_bids` INTEGER NULL
- `shipping_price` REAL NULL
- `image_url` TEXT NULL
- `listing_type` INTEGER NULL
- `end_time` TEXT NULL
- `raw_json` TEXT NOT NULL
- `updated_at` TEXT NOT NULL

### `observations`
Immutable snapshots for change detection and later analytics.

- `id` INTEGER PRIMARY KEY
- `search_text` TEXT NOT NULL
- `item_id` INTEGER NOT NULL
- `observed_at` TEXT NOT NULL
- `current_price` REAL NULL
- `num_bids` INTEGER NULL
- `end_time` TEXT NULL
- `raw_json` TEXT NOT NULL

### `search_runs`
One row per collector run.

- `id` INTEGER PRIMARY KEY
- `search_text` TEXT NOT NULL
- `page` INTEGER NOT NULL
- `page_size` INTEGER NOT NULL
- `result_count` INTEGER NOT NULL
- `started_at` TEXT NOT NULL
- `completed_at` TEXT NOT NULL

## Hard boundaries

Not in the initial MVP:

- bidding or sniping
- proxy/WAF evasion
- CAPTCHA bypass
- scraping private bidder identity
- plaintext bearer-token storage

## Next implementation steps

1. `sgw-core`: request model, API client, DB store, normalization
2. `sgw-cli`: `search`, `sync`, `list`
3. smoke-test against live buyer API
4. later: TUI/MCP/web on the same store
