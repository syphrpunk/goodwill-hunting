use anyhow::Context;
use chrono::Utc;
use clap::{Parser, Subcommand};
use sgw_core::{ApiClient, SearchQuery, Store, TrackedSearchProfile, default_db_path};

#[derive(Debug, Parser)]
#[command(name = "sgw", about = "ShopGoodwill extraction and storage MVP")]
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
        #[arg(long, default_value_t = 1)]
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
            let mut total_new_items = 0usize;
            let mut total_observations = 0usize;
            for page in 1..=pages {
                let request = profile.to_query(page);
                let items = api.search(&request).context("search request failed")?;
                let summary = store.sync_search_items_for_profile(
                    profile.id,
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
                for page in 1..=pages {
                    let request = profile.to_query(page);
                    let items = api.search(&request).context("search request failed")?;
                    let summary = store.sync_search_items_for_profile(
                        profile.id,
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
        Command::DetailSpecs { item_id, db } => {
            let store = Store::open(&db).with_context(|| format!("opening db at {db}"))?;
            let specs = store.latest_computer_specs(item_id)?;
            println!("{}", serde_json::to_string_pretty(&specs)?);
        }
    }

    Ok(())
}
