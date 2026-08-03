use anyhow::Context;
use chrono::Utc;
use clap::{Parser, Subcommand};
use sgw_core::{ApiClient, SearchQuery, Store, default_db_path};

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
    }

    Ok(())
}
