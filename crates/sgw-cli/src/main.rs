mod html;
mod serve;

use anyhow::Context;
use chrono::Utc;
use clap::{Parser, Subcommand};
use sgw_core::{ApiClient, SearchQuery, Store, TrackedSearchProfile, default_db_path};

#[derive(Debug, Parser)]
#[command(
    name = "sgw",
    about = "Local ShopGoodwill listing collector and auction workbench",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Fetch one page of live public search results and print them.
    ///
    /// Current default behavior includes both pickup and shippable listings.
    Search {
        #[arg(long)]
        query: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 40)]
        page_size: u32,
        #[arg(long, help = "Search closed auctions ending within the last N days")]
        closed_days_back: Option<u32>,
    },
    /// Fetch one page of live public search results and persist them to SQLite.
    ///
    /// Sync writes `search_runs`, `items`, and `observations` atomically, and reports
    /// new item inserts separately from recorded observations.
    Sync {
        #[arg(long)]
        query: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 40)]
        page_size: u32,
        #[arg(long, help = "Search closed auctions ending within the last N days")]
        closed_days_back: Option<u32>,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// List the latest stored items.
    List {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Fetch one item's live detail payload and print it.
    Detail {
        #[arg(long)]
        item_id: i64,
    },
    /// Fetch one item's live detail payload and persist a snapshot to SQLite.
    DetailSync {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Show normalized bid-history rows from the latest stored detail snapshot for an item.
    BidHistory {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = 20)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Compare the latest two stored detail snapshots for an item.
    BidHistoryDiff {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Add a tracked category/search profile for recurring snapshots.
    TrackAddCategory {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        label: String,
        #[arg(long, default_value = "")]
        query: String,
        #[arg(long)]
        category_id: i64,
        #[arg(long)]
        cat_ids: String,
        #[arg(long, default_value = "1")]
        sort_column: String,
        #[arg(long, default_value_t = false)]
        desc: bool,
        #[arg(long, default_value_t = 40)]
        page_size: u32,
        #[arg(long, default_value_t = true)]
        use_buyer_prefs: bool,
        #[arg(
            long,
            default_value = "all",
            help = "Relevance filter: `all` needs every search token in the title, `any` needs one"
        )]
        relevance: String,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// List tracked category/search profiles.
    TrackList {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Run one tracked profile for N pages and persist the snapshots.
    TrackSync {
        #[arg(long)]
        slug: String,
        #[arg(long, default_value_t = 1)]
        pages: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Change the sort order of a tracked profile (sort column + direction).
    ///
    /// `--sort-column 1` with ascending order is ShopGoodwill's "ending soonest",
    /// which is what surfaces live auctions; descending returns buy-it-now stock.
    TrackSetSort {
        #[arg(long)]
        slug: String,
        #[arg(long, default_value = "1")]
        sort_column: String,
        #[arg(long, default_value_t = false)]
        desc: bool,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Restrict a profile to one category subtree (e.g. `170` cameras, `7` electronics).
    ///
    /// `--cat-ids` must be the bare category id; ShopGoodwill ignores values like
    /// `0,-1,170` and then quietly returns every category.
    TrackSetCategory {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        category_id: i64,
        #[arg(long)]
        cat_ids: String,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Change how strictly a profile filters results (`all` or `any` token match).
    TrackSetRelevance {
        #[arg(long)]
        slug: String,
        #[arg(long, default_value = "all")]
        mode: String,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Set a recurring schedule in hours for one tracked profile.
    TrackSetSchedule {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        every_hours: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Run all due tracked profiles once.
    TrackSyncDue {
        #[arg(long, default_value_t = 3)]
        pages: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// List recent sync runs for one tracked profile.
    TrackRuns {
        #[arg(long)]
        slug: String,
        #[arg(long, default_value_t = 10)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Show latest items from one tracked profile, optionally narrowed by keyword.
    TrackItems {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        keyword: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Show the latest tracked-profile items enriched for terminal/TUI review.
    TrackReview {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        keyword: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Fetch and persist detail snapshots for tracked keyword items (rate limited).
    ///
    /// Detail snapshots are what make descriptions, and therefore mined specs,
    /// available locally. Items whose newest snapshot is younger than
    /// `--max-age-hours` are skipped unless `--refresh` is passed.
    TrackDetailSync {
        #[arg(long, help = "Profile slug; omit to cover every tracked profile")]
        slug: Option<String>,
        #[arg(long, default_value_t = 40)]
        limit: u32,
        #[arg(long, default_value_t = 1500)]
        delay_ms: u64,
        #[arg(long, default_value_t = 24)]
        max_age_hours: u32,
        #[arg(long, default_value_t = false)]
        refresh: bool,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Compare the latest two runs for one tracked profile.
    TrackDiff {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        keyword: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Add or update a manually interesting item in the watchlist.
    WatchAdd {
        #[arg(long)]
        item_id: i64,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// List manually marked watchlist items.
    WatchList {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Show watchlist time-series summaries from stored observations.
    WatchSummary {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Show watchlist rows enriched for terminal/TUI review.
    WatchReview {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Refresh detail snapshots for all watchlist items.
    WatchDetailSync {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Remove one item from the watchlist.
    WatchRemove {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Show one item's full drilldown: state, description, specs, gallery,
    /// bid history and diffs, watch/ignore state, and the profiles that surfaced it.
    ItemReview {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Print the dashboard payload (profiles, keyword rows, watchlist) as JSON.
    Dashboard {
        #[arg(long, default_value_t = 200)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Write a self-contained HTML dashboard file from the local store.
    Report {
        #[arg(long, default_value = "./sgw-dashboard.html")]
        out: String,
        #[arg(long, default_value_t = 200)]
        limit: u32,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Serve the HTML dashboard locally (loopback only, live data).
    Serve {
        #[arg(long, default_value_t = 8787)]
        port: u16,
        #[arg(long, default_value_t = 200)]
        limit: u32,
        #[arg(long, default_value_t = false)]
        open: bool,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Mark an item as ignored (the opposite of watching it).
    IgnoreAdd {
        #[arg(long)]
        item_id: i64,
        #[arg(long)]
        reason: Option<String>,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Stop ignoring an item.
    IgnoreRemove {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// List ignored items.
    IgnoreList {
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
    /// Extract normalized computer specs from the latest stored detail snapshot.
    DetailSpecs {
        #[arg(long)]
        item_id: i64,
        #[arg(long, default_value_t = default_db_path())]
        db: String,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Search {
            query,
            page,
            page_size,
            closed_days_back,
        } => {
            let api = ApiClient::new()?;
            let request = match closed_days_back {
                Some(days_back) => {
                    let ending_date = Utc::now().format("%-m/%-d/%Y").to_string();
                    SearchQuery::for_closed_term(&query, page, page_size, days_back, &ending_date)
                }
                None => SearchQuery::for_term(&query, page, page_size),
            };
            let items = api.search(&request).context("search request failed")?;
            println!("{}", serde_json::to_string_pretty(&items)?);
        }
        Command::Sync {
            query,
            page,
            page_size,
            closed_days_back,
            db,
        } => {
            let api = ApiClient::new()?;
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let request = match closed_days_back {
                Some(days_back) => {
                    let ending_date = Utc::now().format("%-m/%-d/%Y").to_string();
                    SearchQuery::for_closed_term(&query, page, page_size, days_back, &ending_date)
                }
                None => SearchQuery::for_term(&query, page, page_size),
            };
            let items = api.search(&request).context("search request failed")?;
            let observed_at = Utc::now();
            let summary = store.sync_search_items(&query, page, page_size, observed_at, &items)?;
            println!(
                "synced {} new items and {} observations into {} (run {})",
                summary.inserted_items, summary.recorded_observations, db, summary.run_id
            );
        }
        Command::List { db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            for item in store.list_items()? {
                println!(
                    "{:<10}  {:>8}  {:>4} bids  {}",
                    item.item_id,
                    item.current_price
                        .map(|v| format!("${v:.2}"))
                        .unwrap_or_else(|| "-".to_string()),
                    item.num_bids
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                    item.title
                );
            }
        }
        Command::Detail { item_id } => {
            let api = ApiClient::new()?;
            let detail = api
                .item_detail(item_id)
                .context("item detail request failed")?;
            println!("{}", serde_json::to_string_pretty(&detail)?);
        }
        Command::DetailSync { item_id, db } => {
            let api = ApiClient::new()?;
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let detail = api
                .item_detail(item_id)
                .context("item detail request failed")?;
            let summary = store.sync_item_detail(Utc::now(), &detail)?;
            println!(
                "synced detail snapshot {} for item {} into {}",
                summary.snapshot_id, summary.item_id, db
            );
        }
        Command::BidHistory { item_id, limit, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let rows = store.latest_bid_history(item_id, limit)?;
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        Command::BidHistoryDiff { item_id, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let diff = store.latest_bid_history_diff(item_id)?;
            println!("{}", serde_json::to_string_pretty(&diff)?);
        }
        Command::TrackAddCategory {
            slug,
            label,
            query,
            category_id,
            cat_ids,
            sort_column,
            desc,
            page_size,
            use_buyer_prefs,
            relevance,
            db,
        } => {
            let now = Utc::now();
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let profile = TrackedSearchProfile {
                id: 0,
                slug,
                label,
                search_text: query,
                category_id,
                cat_ids,
                sort_column,
                sort_descending: desc,
                page_size,
                use_buyer_prefs,
                search_closed_auctions: false,
                closed_days_back: 0,
                enabled: true,
                relevance_mode: relevance.to_lowercase(),
                schedule_every_hours: None,
                last_run_at: None,
                created_at: now,
                updated_at: now,
            };
            let profile_id = store.create_tracked_profile(&profile)?;
            println!("created tracked profile {} in {}", profile_id, db);
        }
        Command::TrackList { db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&store.list_tracked_profiles()?)?
            );
        }
        Command::TrackSync { slug, pages, db } => {
            let api = ApiClient::new()?;
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let profile = store
                .get_tracked_profile_by_slug(&slug)?
                .with_context(|| format!("no tracked profile found for slug {slug}"))?;
            let observed_at = Utc::now();
            // One batch id per invocation: all pages belong to this collection pass.
            let batch = format!("{}-{}", observed_at.timestamp_millis(), profile.slug);
            let mut total_new_items = 0usize;
            let mut total_observations = 0usize;
            for page in 1..=pages {
                let request = profile.to_query(page);
                let items = api.search(&request).context("search request failed")?;
                let summary = store.sync_search_items_for_profile_batch(
                    profile.id,
                    Some(&batch),
                    &profile.search_text,
                    page,
                    profile.page_size,
                    observed_at,
                    &items,
                )?;
                total_new_items += summary.inserted_items;
                total_observations += summary.recorded_observations;
            }
            println!(
                "synced profile {} across {} page(s): {} new items, {} observations into {}",
                profile.slug, pages, total_new_items, total_observations, db
            );
        }
        Command::TrackSetCategory {
            slug,
            category_id,
            cat_ids,
            db,
        } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let changed = store.set_profile_category(&slug, category_id, &cat_ids)?;
            println!(
                "category_set={} slug={} category_id={} cat_ids={} db={}",
                changed, slug, category_id, cat_ids, db
            );
        }
        Command::TrackSetRelevance { slug, mode, db } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let changed = store.set_profile_relevance(&slug, &mode)?;
            println!(
                "relevance_set={} slug={} mode={} db={}",
                changed, slug, mode, db
            );
        }
        Command::TrackSetSort {
            slug,
            sort_column,
            desc,
            db,
        } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let changed = store.set_profile_sort(&slug, &sort_column, desc)?;
            println!(
                "sort_set={} slug={} sort_column={} descending={} db={}",
                changed, slug, sort_column, desc, db
            );
        }
        Command::TrackSetSchedule {
            slug,
            every_hours,
            db,
        } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let changed = store.set_profile_schedule(&slug, Some(every_hours))?;
            println!(
                "schedule_set={} slug={} every_hours={} db={}",
                changed, slug, every_hours, db
            );
        }
        Command::TrackSyncDue { pages, db } => {
            let api = ApiClient::new()?;
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let due = store.due_tracked_profiles(Utc::now())?;
            let mut synced_profiles = 0usize;
            let mut total_new_items = 0usize;
            let mut total_observations = 0usize;
            for profile in due {
                synced_profiles += 1;
                let observed_at = Utc::now();
                let batch = format!("{}-{}", observed_at.timestamp_millis(), profile.slug);
                for page in 1..=pages {
                    let request = profile.to_query(page);
                    let items = api.search(&request).context("search request failed")?;
                    let summary = store.sync_search_items_for_profile_batch(
                        profile.id,
                        Some(&batch),
                        &profile.search_text,
                        page,
                        profile.page_size,
                        observed_at,
                        &items,
                    )?;
                    total_new_items += summary.inserted_items;
                    total_observations += summary.recorded_observations;
                }
            }
            println!(
                "synced {} due profile(s): {} new items, {} observations into {}",
                synced_profiles, total_new_items, total_observations, db
            );
        }
        Command::TrackRuns { slug, limit, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let runs = store.list_profile_runs(&slug, limit)?;
            println!("{}", serde_json::to_string_pretty(&runs)?);
        }
        Command::TrackItems {
            slug,
            keyword,
            limit,
            db,
        } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let rows = store.latest_profile_items(&slug, keyword.as_deref(), limit)?;
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        Command::TrackReview {
            slug,
            keyword,
            limit,
            db,
        } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let rows = store.latest_profile_review(&slug, keyword.as_deref(), limit)?;
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        Command::TrackDetailSync {
            slug,
            limit,
            delay_ms,
            max_age_hours,
            refresh,
            db,
        } => {
            let api = ApiClient::new()?;
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let profiles = match slug {
                Some(slug) => vec![slug],
                None => store
                    .list_tracked_profiles()?
                    .into_iter()
                    .map(|profile| profile.slug)
                    .collect(),
            };

            let mut seen = std::collections::BTreeSet::new();
            let mut fetched = 0usize;
            let mut skipped = 0usize;
            let mut failed = 0usize;
            let cutoff = Utc::now() - chrono::Duration::hours(i64::from(max_age_hours));

            for profile in profiles {
                for item_id in store.latest_profile_item_ids(&profile, limit)? {
                    if !seen.insert(item_id) {
                        continue;
                    }
                    let fresh = store
                        .detail_fetched_at(item_id)?
                        .map(|fetched_at| fetched_at > cutoff)
                        .unwrap_or(false);
                    if fresh && !refresh {
                        skipped += 1;
                        continue;
                    }
                    if fetched > 0 && delay_ms > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                    }
                    match api.item_detail(item_id) {
                        Ok(detail) => {
                            store.sync_item_detail(Utc::now(), &detail)?;
                            fetched += 1;
                        }
                        Err(err) => {
                            failed += 1;
                            eprintln!("detail fetch failed for {item_id}: {err}");
                        }
                    }
                }
            }
            println!(
                "detail sync into {db}: {fetched} fetched, {skipped} fresh/skipped, {failed} failed"
            );
        }
        Command::TrackDiff {
            slug,
            keyword,
            limit,
            db,
        } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let diff = store.latest_profile_diff(&slug, keyword.as_deref(), limit)?;
            println!("{}", serde_json::to_string_pretty(&diff)?);
        }
        Command::WatchAdd { item_id, notes, db } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            store.upsert_watchlist_entry(item_id, notes.as_deref(), Utc::now())?;
            println!("watchlisted item {} in {}", item_id, db);
        }
        Command::WatchList { db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let rows = store.list_watchlist_entries()?;
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        Command::WatchSummary { db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let rows = store.watchlist_summaries()?;
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        Command::WatchReview { db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let rows = store.watchlist_review()?;
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        Command::WatchDetailSync { db } => {
            let api = ApiClient::new()?;
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let item_ids = store.watchlist_item_ids()?;
            let mut snapshot_count = 0usize;
            for item_id in item_ids {
                let detail = api
                    .item_detail(item_id)
                    .context("item detail request failed")?;
                store.sync_item_detail(Utc::now(), &detail)?;
                snapshot_count += 1;
            }
            println!(
                "synced {} watchlist detail snapshot(s) into {}",
                snapshot_count, db
            );
        }
        Command::WatchRemove { item_id, db } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let removed = store.remove_watchlist_entry(item_id)?;
            println!("removed={} item_id={} db={}", removed, item_id, db);
        }
        Command::ItemReview { item_id, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let detail = store
                .item_review_detail(item_id)?
                .with_context(|| format!("item {item_id} is not in {db}"))?;
            println!("{}", serde_json::to_string_pretty(&detail)?);
        }
        Command::Dashboard { limit, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let dashboard = store.dashboard(limit)?;
            println!("{}", serde_json::to_string_pretty(&dashboard)?);
        }
        Command::Report { out, limit, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let dashboard = store.dashboard(limit)?;
            let rendered = html::render_dashboard_html(&dashboard, false);
            if let Some(parent) = std::path::Path::new(&out).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            std::fs::write(&out, rendered).with_context(|| format!("writing {out}"))?;
            println!(
                "wrote {} dashboard with {} keyword(s), {} row(s), {} watchlisted item(s) from {}",
                out,
                dashboard.profiles.len(),
                dashboard.rows.len(),
                dashboard.watchlist.len(),
                db
            );
        }
        Command::Serve {
            port,
            limit,
            open,
            db,
        } => {
            if limit == 0 {
                anyhow::bail!("--limit must be greater than zero");
            }
            serve::serve(&db, port, open, limit)?;
        }
        Command::IgnoreAdd {
            item_id,
            reason,
            db,
        } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            store.upsert_ignored_item(item_id, reason.as_deref(), Utc::now())?;
            println!("ignoring item {item_id} in {db}");
        }
        Command::IgnoreRemove { item_id, db } => {
            let mut store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let removed = store.remove_ignored_item(item_id)?;
            println!("removed={} item_id={} db={}", removed, item_id, db);
        }
        Command::IgnoreList { db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            println!("{}", serde_json::to_string_pretty(&store.ignored_items()?)?);
        }
        Command::DetailSpecs { item_id, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let specs = store.latest_computer_specs(item_id)?;
            println!("{}", serde_json::to_string_pretty(&specs)?);
        }
    }

    Ok(())
}
