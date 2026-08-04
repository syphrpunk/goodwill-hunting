use chrono::{DateTime, Utc};
use regex::Regex;
use reqwest::blocking::Client;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const SEARCH_URL: &str = "https://buyerapi.shopgoodwill.com/api/Search/ItemListing";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub is_size: bool,
    pub is_wedding_catagory: String,
    pub is_multiple_category_ids: bool,
    pub is_from_header_menu_tab: bool,
    pub layout: String,
    pub is_from_home_page: bool,
    pub search_text: String,
    pub selected_group: String,
    pub selected_category_ids: String,
    pub selected_seller_ids: String,
    pub low_price: String,
    pub high_price: String,
    pub search_buy_now_only: String,
    pub search_pickup_only: String,
    pub search_no_pickup_only: String,
    pub search_one_cent_shipping_only: String,
    pub search_descriptions: String,
    pub search_closed_auctions: String,
    pub closed_auction_ending_date: String,
    pub closed_auction_days_back: String,
    pub search_canada_shipping: String,
    pub search_international_shipping_only: String,
    pub sort_column: String,
    pub page: String,
    pub page_size: String,
    pub sort_descending: String,
    pub saved_search_id: i64,
    pub use_buyer_prefs: String,
    #[serde(rename = "searchUSOnlyShipping")]
    pub search_us_only_shipping: String,
    pub category_level_no: String,
    pub category_level: i64,
    pub category_id: i64,
    pub part_number: String,
    pub cat_ids: String,
}

impl SearchQuery {
    pub fn for_term(term: &str, page: u32, page_size: u32) -> Self {
        Self::base(term, page, page_size)
    }

    pub fn for_closed_term(
        term: &str,
        page: u32,
        page_size: u32,
        days_back: u32,
        ending_date: &str,
    ) -> Self {
        let mut query = Self::base(term, page, page_size);
        query.search_closed_auctions = "true".to_string();
        query.closed_auction_days_back = days_back.to_string();
        query.closed_auction_ending_date = ending_date.to_string();
        query
    }

    fn base(term: &str, page: u32, page_size: u32) -> Self {
        Self {
            is_size: false,
            is_wedding_catagory: "false".to_string(),
            is_multiple_category_ids: false,
            is_from_header_menu_tab: false,
            layout: String::new(),
            is_from_home_page: false,
            search_text: term.to_string(),
            selected_group: String::new(),
            selected_category_ids: String::new(),
            selected_seller_ids: String::new(),
            low_price: "0".to_string(),
            high_price: "999999".to_string(),
            search_buy_now_only: String::new(),
            search_pickup_only: "false".to_string(),
            search_no_pickup_only: "false".to_string(),
            search_one_cent_shipping_only: "false".to_string(),
            search_descriptions: "false".to_string(),
            search_closed_auctions: "false".to_string(),
            closed_auction_ending_date: "1/1/1".to_string(),
            closed_auction_days_back: "0".to_string(),
            search_canada_shipping: "false".to_string(),
            search_international_shipping_only: "false".to_string(),
            sort_column: "1".to_string(),
            page: page.to_string(),
            page_size: page_size.to_string(),
            sort_descending: "false".to_string(),
            saved_search_id: 0,
            use_buyer_prefs: "true".to_string(),
            search_us_only_shipping: "false".to_string(),
            category_level_no: "1".to_string(),
            category_level: 1,
            category_id: 0,
            part_number: String::new(),
            cat_ids: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackedSearchProfile {
    pub id: i64,
    pub slug: String,
    pub label: String,
    pub search_text: String,
    pub category_id: i64,
    pub cat_ids: String,
    pub sort_column: String,
    pub sort_descending: bool,
    pub page_size: u32,
    pub use_buyer_prefs: bool,
    pub search_closed_auctions: bool,
    pub closed_days_back: u32,
    pub enabled: bool,
    pub schedule_every_hours: Option<u32>,
    pub last_run_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TrackedSearchProfile {
    pub fn to_query(&self, page: u32) -> SearchQuery {
        let mut query = SearchQuery::base(&self.search_text, page, self.page_size);
        query.category_id = self.category_id;
        query.cat_ids = self.cat_ids.clone();
        query.selected_category_ids = self.cat_ids.clone();
        query.sort_column = self.sort_column.clone();
        query.sort_descending = self.sort_descending.to_string();
        query.use_buyer_prefs = self.use_buyer_prefs.to_string();
        query.search_closed_auctions = self.search_closed_auctions.to_string();
        query.closed_auction_days_back = self.closed_days_back.to_string();
        if self.search_closed_auctions && self.closed_days_back > 0 {
            query.closed_auction_ending_date = Utc::now().format("%-m/%-d/%Y").to_string();
        }
        query
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchItem {
    #[serde(rename = "itemId")]
    pub item_id: i64,
    pub title: String,
    #[serde(rename = "currentPrice")]
    pub current_price: Option<f64>,
    #[serde(rename = "numBids")]
    pub num_bids: Option<i64>,
    #[serde(rename = "minimumBid")]
    pub minimum_bid: Option<f64>,
    #[serde(rename = "buyNowPrice")]
    pub buy_now_price: Option<f64>,
    #[serde(rename = "imageURL")]
    pub image_url: Option<String>,
    #[serde(rename = "endTime")]
    pub end_time: Option<String>,
    #[serde(rename = "sellerId")]
    pub seller_id: Option<i64>,
    #[serde(rename = "categoryName")]
    pub category_name: Option<String>,
    #[serde(rename = "listingType")]
    pub listing_type: Option<i64>,
    #[serde(rename = "shippingPrice")]
    pub shipping_price: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BidHistoryEntry {
    pub amount: Option<f64>,
    pub bidder_name: Option<String>,
    pub time: Option<String>,
    pub quantity: Option<i64>,
    pub quantity_won: Option<i64>,
    pub buy_now: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemDetail {
    pub item_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub current_price: Option<f64>,
    pub minimum_bid: Option<f64>,
    pub buy_now_price: Option<f64>,
    pub number_of_bids: Option<i64>,
    pub default_shipping_price: Option<f64>,
    pub seller_company_name: Option<String>,
    pub end_time: Option<String>,
    pub image_url_string: Option<String>,
    pub bid_summary: Vec<BidHistoryEntry>,
    pub auction_closed: Option<bool>,
    pub raw: Value,
}

impl ItemDetail {
    pub fn from_value(value: Value) -> anyhow::Result<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct WireItemDetail {
            #[serde(rename = "itemId")]
            item_id: i64,
            title: String,
            description: Option<String>,
            current_price: Option<f64>,
            minimum_bid: Option<f64>,
            buy_now_price: Option<f64>,
            number_of_bids: Option<i64>,
            default_shipping_price: Option<f64>,
            seller_company_name: Option<String>,
            end_time: Option<String>,
            image_url_string: Option<String>,
            bid_history: Option<WireBidHistory>,
        }

        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct WireBidHistory {
            auction_closed: Option<bool>,
            #[serde(default)]
            bid_summary: Vec<BidHistoryEntry>,
        }

        let wire: WireItemDetail = serde_json::from_value(value.clone())?;
        let bid_history = wire.bid_history;
        Ok(Self {
            item_id: wire.item_id,
            title: wire.title,
            description: wire.description,
            current_price: wire.current_price,
            minimum_bid: wire.minimum_bid,
            buy_now_price: wire.buy_now_price,
            number_of_bids: wire.number_of_bids,
            default_shipping_price: wire.default_shipping_price,
            seller_company_name: wire.seller_company_name,
            end_time: wire.end_time,
            image_url_string: wire.image_url_string,
            bid_summary: bid_history
                .as_ref()
                .map(|bh| bh.bid_summary.clone())
                .unwrap_or_default(),
            auction_closed: bid_history.and_then(|bh| bh.auction_closed),
            raw: value,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemRecord {
    pub item_id: i64,
    pub title: String,
    pub current_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub minimum_bid: Option<f64>,
    pub buy_now_price: Option<f64>,
    pub image_url: Option<String>,
    pub end_time: Option<String>,
    pub seller_id: Option<i64>,
    pub category_name: Option<String>,
    pub listing_type: Option<i64>,
    pub shipping_price: Option<f64>,
    pub raw_json: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDetailRecord {
    pub item_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub current_price: Option<f64>,
    pub minimum_bid: Option<f64>,
    pub buy_now_price: Option<f64>,
    pub number_of_bids: Option<i64>,
    pub default_shipping_price: Option<f64>,
    pub seller_company_name: Option<String>,
    pub end_time: Option<String>,
    pub image_url_string: Option<String>,
    pub raw_json: String,
    pub fetched_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BidHistoryEntryRecord {
    pub item_id: i64,
    pub fetched_at: DateTime<Utc>,
    pub auction_closed: Option<bool>,
    pub amount: Option<f64>,
    pub bidder_name: Option<String>,
    pub bid_time: Option<String>,
    pub quantity: Option<i64>,
    pub quantity_won: Option<i64>,
    pub buy_now: Option<bool>,
    pub ordinal: usize,
}

impl ItemRecord {
    pub fn from_search_item(item: &SearchItem, observed_at: DateTime<Utc>) -> anyhow::Result<Self> {
        Ok(Self {
            item_id: item.item_id,
            title: item.title.clone(),
            current_price: item.current_price,
            num_bids: item.num_bids,
            minimum_bid: item.minimum_bid,
            buy_now_price: item.buy_now_price,
            image_url: item.image_url.clone(),
            end_time: item.end_time.clone(),
            seller_id: item.seller_id,
            category_name: item.category_name.clone(),
            listing_type: item.listing_type,
            shipping_price: item.shipping_price,
            raw_json: serde_json::to_string(item)?,
            updated_at: observed_at,
        })
    }
}

impl ItemDetailRecord {
    pub fn from_item_detail(
        detail: &ItemDetail,
        fetched_at: DateTime<Utc>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            item_id: detail.item_id,
            title: detail.title.clone(),
            description: detail.description.clone(),
            current_price: detail.current_price,
            minimum_bid: detail.minimum_bid,
            buy_now_price: detail.buy_now_price,
            number_of_bids: detail.number_of_bids,
            default_shipping_price: detail.default_shipping_price,
            seller_company_name: detail.seller_company_name.clone(),
            end_time: detail.end_time.clone(),
            image_url_string: detail.image_url_string.clone(),
            raw_json: serde_json::to_string(&detail.raw)?,
            fetched_at,
        })
    }
}

impl BidHistoryEntryRecord {
    pub fn from_item_detail(
        detail: &ItemDetail,
        fetched_at: DateTime<Utc>,
    ) -> anyhow::Result<Vec<Self>> {
        Ok(detail
            .bid_summary
            .iter()
            .enumerate()
            .map(|(ordinal, entry)| Self {
                item_id: detail.item_id,
                fetched_at,
                auction_closed: detail.auction_closed,
                amount: entry.amount,
                bidder_name: entry.bidder_name.clone(),
                bid_time: entry.time.clone(),
                quantity: entry.quantity,
                quantity_won: entry.quantity_won,
                buy_now: entry.buy_now,
                ordinal,
            })
            .collect())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponseEnvelope {
    #[serde(rename = "searchResults")]
    pub search_results: SearchResults,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResults {
    pub items: Vec<SearchItem>,
    #[serde(default, rename = "itemCount")]
    pub item_count: Option<i64>,
    #[serde(default, rename = "totalResults")]
    pub total_results: Option<i64>,
    #[serde(default, rename = "pageNumber")]
    pub page_number: Option<i64>,
    #[serde(default, rename = "pageSize")]
    pub page_size: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct SyncSummary {
    pub inserted_items: usize,
    pub recorded_observations: usize,
    pub run_id: i64,
}

#[derive(Debug, Clone)]
pub struct DetailSyncSummary {
    pub item_id: i64,
    pub snapshot_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRunRow {
    pub run_id: i64,
    pub profile_id: i64,
    pub profile_slug: String,
    pub page: u32,
    pub page_size: u32,
    pub result_count: u32,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileItemRow {
    pub run_id: i64,
    pub item_id: i64,
    pub title: String,
    pub current_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub end_time: Option<String>,
    pub first_seen_in_profile: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileReviewRow {
    pub run_id: i64,
    pub item_id: i64,
    pub title: String,
    pub current_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub end_time: Option<String>,
    pub first_seen_in_profile: bool,
    pub watched: bool,
    pub watch_notes: Option<String>,
    pub latest_detail_fetched_at: Option<DateTime<Utc>>,
    pub cpu_model: Option<String>,
    pub ram_gb: Option<u32>,
    pub storage_gb: Option<u32>,
    pub storage_kind: Option<String>,
    pub os: Option<String>,
    pub form_factor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDeltaRow {
    pub item_id: i64,
    pub title: String,
    pub previous_price: Option<f64>,
    pub latest_price: Option<f64>,
    pub previous_num_bids: Option<i64>,
    pub latest_num_bids: Option<i64>,
    pub previous_end_time: Option<String>,
    pub latest_end_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDiff {
    pub profile_slug: String,
    pub latest_run_id: i64,
    pub previous_run_id: i64,
    pub new_items: Vec<ProfileDeltaRow>,
    pub disappeared_items: Vec<ProfileDeltaRow>,
    pub price_changed_items: Vec<ProfileDeltaRow>,
    pub bid_count_changed_items: Vec<ProfileDeltaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchlistEntryRow {
    pub item_id: i64,
    pub title: String,
    pub current_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchlistSummaryRow {
    pub item_id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub first_observed_at: Option<DateTime<Utc>>,
    pub latest_observed_at: Option<DateTime<Utc>>,
    pub first_price: Option<f64>,
    pub latest_price: Option<f64>,
    pub price_delta: Option<f64>,
    pub first_num_bids: Option<i64>,
    pub latest_num_bids: Option<i64>,
    pub bid_delta: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchlistReviewRow {
    pub item_id: i64,
    pub title: String,
    pub watch_notes: Option<String>,
    pub first_observed_at: Option<DateTime<Utc>>,
    pub latest_observed_at: Option<DateTime<Utc>>,
    pub first_price: Option<f64>,
    pub latest_price: Option<f64>,
    pub price_delta: Option<f64>,
    pub first_num_bids: Option<i64>,
    pub latest_num_bids: Option<i64>,
    pub bid_delta: Option<i64>,
    pub latest_detail_fetched_at: Option<DateTime<Utc>>,
    pub cpu_model: Option<String>,
    pub ram_gb: Option<u32>,
    pub storage_gb: Option<u32>,
    pub storage_kind: Option<String>,
    pub os: Option<String>,
    pub form_factor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerSpecs {
    pub cpu_model: Option<String>,
    pub ram_gb: Option<u32>,
    pub storage_gb: Option<u32>,
    pub storage_kind: Option<String>,
    pub os: Option<String>,
    pub form_factor: Option<String>,
}

impl ComputerSpecs {
    pub fn from_item_detail(detail: &ItemDetail) -> Self {
        let mut text = detail.title.clone();
        if let Some(description) = &detail.description {
            text.push(' ');
            text.push_str(description);
        }
        let cpu_model =
            Regex::new(r"(?i)(Intel Core i[3579][- ]?[A-Z0-9]+|AMD Ryzen [3579] [A-Z0-9]+)")
                .ok()
                .and_then(|re| re.find(&text).map(|m| m.as_str().trim().replace("  ", " ")));
        let ram_gb = Regex::new(r"(?i)\b(\d{1,3})\s*GB\s*RAM\b")
            .ok()
            .and_then(|re| re.captures(&text))
            .and_then(|caps| caps.get(1))
            .and_then(|m| m.as_str().parse::<u32>().ok());
        let (storage_gb, storage_kind) = Regex::new(r"(?i)\b(\d{2,4})\s*GB\s*(SSD|HDD|NVMe)\b")
            .ok()
            .and_then(|re| re.captures(&text))
            .map(|caps| {
                let size = caps.get(1).and_then(|m| m.as_str().parse::<u32>().ok());
                let kind = caps.get(2).map(|m| m.as_str().to_uppercase());
                (size, kind)
            })
            .unwrap_or((None, None));
        let os = Regex::new(
            r"(?i)\b(Windows\s+1[01](?:\s+Pro)?|Windows\s+10\s+Pro|Ubuntu|Chrome OS|macOS)\b",
        )
        .ok()
        .and_then(|re| re.find(&text).map(|m| m.as_str().trim().replace("  ", " ")));
        let form_factor =
            Regex::new(r"(?i)\b(Micro Desktop|Mini PC|Desktop|Laptop|Notebook|Tower|SFF)\b")
                .ok()
                .and_then(|re| {
                    re.find(&text).map(|m| {
                        let matched = m.as_str();
                        if matched.eq_ignore_ascii_case("sff") {
                            "SFF".to_string()
                        } else {
                            matched.to_string()
                        }
                    })
                });
        Self {
            cpu_model,
            ram_gb,
            storage_gb,
            storage_kind,
            os,
            form_factor,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BidHistoryRow {
    pub snapshot_id: i64,
    pub item_id: i64,
    pub fetched_at: DateTime<Utc>,
    pub auction_closed: Option<bool>,
    pub amount: Option<f64>,
    pub bidder_name: Option<String>,
    pub bid_time: Option<String>,
    pub quantity: Option<i64>,
    pub quantity_won: Option<i64>,
    pub buy_now: Option<bool>,
    pub ordinal: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BidHistoryDiff {
    pub item_id: i64,
    pub latest_snapshot_id: i64,
    pub previous_snapshot_id: i64,
    pub latest_bid_count: i64,
    pub previous_bid_count: i64,
    pub new_bid_count: i64,
    pub latest_current_price: Option<f64>,
    pub previous_current_price: Option<f64>,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS tracked_search_profiles (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                slug TEXT NOT NULL UNIQUE,
                label TEXT NOT NULL,
                search_text TEXT NOT NULL,
                category_id INTEGER NOT NULL,
                cat_ids TEXT NOT NULL,
                sort_column TEXT NOT NULL,
                sort_descending INTEGER NOT NULL,
                page_size INTEGER NOT NULL,
                use_buyer_prefs INTEGER NOT NULL,
                search_closed_auctions INTEGER NOT NULL,
                closed_days_back INTEGER NOT NULL,
                enabled INTEGER NOT NULL,
                schedule_every_hours INTEGER,
                last_run_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS items (
                item_id INTEGER PRIMARY KEY,
                title TEXT NOT NULL,
                seller_id INTEGER,
                category_name TEXT,
                current_price REAL,
                minimum_bid REAL,
                buy_now_price REAL,
                num_bids INTEGER,
                shipping_price REAL,
                image_url TEXT,
                listing_type INTEGER,
                end_time TEXT,
                raw_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS observations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                run_id INTEGER,
                search_text TEXT NOT NULL,
                item_id INTEGER NOT NULL,
                observed_at TEXT NOT NULL,
                current_price REAL,
                num_bids INTEGER,
                end_time TEXT,
                raw_json TEXT NOT NULL,
                FOREIGN KEY (item_id) REFERENCES items(item_id),
                FOREIGN KEY (run_id) REFERENCES search_runs(id)
            );
            CREATE INDEX IF NOT EXISTS idx_observations_item_id ON observations(item_id);
            CREATE INDEX IF NOT EXISTS idx_observations_search_text ON observations(search_text);
            CREATE TABLE IF NOT EXISTS search_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id INTEGER,
                search_text TEXT NOT NULL,
                page INTEGER NOT NULL,
                page_size INTEGER NOT NULL,
                result_count INTEGER NOT NULL,
                started_at TEXT NOT NULL,
                completed_at TEXT NOT NULL,
                FOREIGN KEY (profile_id) REFERENCES tracked_search_profiles(id)
            );
            CREATE TABLE IF NOT EXISTS watchlist_entries (
                item_id INTEGER PRIMARY KEY,
                notes TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (item_id) REFERENCES items(item_id)
            );
            CREATE TABLE IF NOT EXISTS item_detail_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                item_id INTEGER NOT NULL,
                fetched_at TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT,
                current_price REAL,
                minimum_bid REAL,
                buy_now_price REAL,
                number_of_bids INTEGER,
                default_shipping_price REAL,
                seller_company_name TEXT,
                end_time TEXT,
                image_url_string TEXT,
                raw_json TEXT NOT NULL,
                FOREIGN KEY (item_id) REFERENCES items(item_id)
            );
            CREATE INDEX IF NOT EXISTS idx_item_detail_snapshots_item_id ON item_detail_snapshots(item_id);
            CREATE TABLE IF NOT EXISTS bid_history_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                snapshot_id INTEGER NOT NULL,
                item_id INTEGER NOT NULL,
                fetched_at TEXT NOT NULL,
                auction_closed INTEGER,
                amount REAL,
                bidder_name TEXT,
                bid_time TEXT,
                quantity INTEGER,
                quantity_won INTEGER,
                buy_now INTEGER,
                ordinal INTEGER NOT NULL,
                FOREIGN KEY (snapshot_id) REFERENCES item_detail_snapshots(id),
                FOREIGN KEY (item_id) REFERENCES items(item_id)
            );
            CREATE INDEX IF NOT EXISTS idx_bid_history_entries_snapshot_id ON bid_history_entries(snapshot_id);
            CREATE INDEX IF NOT EXISTS idx_bid_history_entries_item_id ON bid_history_entries(item_id);
            "#,
        )?;
        let has_profile_id = {
            let mut stmt = conn.prepare("PRAGMA table_info(search_runs)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut found = false;
            for row in rows {
                if row? == "profile_id" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_profile_id {
            conn.execute(
                "ALTER TABLE search_runs ADD COLUMN profile_id INTEGER REFERENCES tracked_search_profiles(id)",
                [],
            )?;
        }
        let has_schedule_every_hours = {
            let mut stmt = conn.prepare("PRAGMA table_info(tracked_search_profiles)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut cols = Vec::new();
            for row in rows {
                cols.push(row?);
            }
            cols.contains(&"schedule_every_hours".to_string())
        };
        if !has_schedule_every_hours {
            conn.execute(
                "ALTER TABLE tracked_search_profiles ADD COLUMN schedule_every_hours INTEGER",
                [],
            )?;
        }
        let has_last_run_at = {
            let mut stmt = conn.prepare("PRAGMA table_info(tracked_search_profiles)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut cols = Vec::new();
            for row in rows {
                cols.push(row?);
            }
            cols.contains(&"last_run_at".to_string())
        };
        if !has_last_run_at {
            conn.execute(
                "ALTER TABLE tracked_search_profiles ADD COLUMN last_run_at TEXT",
                [],
            )?;
        }
        let has_observation_run_id = {
            let mut stmt = conn.prepare("PRAGMA table_info(observations)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut found = false;
            for row in rows {
                if row? == "run_id" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_observation_run_id {
            conn.execute(
                "ALTER TABLE observations ADD COLUMN run_id INTEGER REFERENCES search_runs(id)",
                [],
            )?;
        }
        Ok(Self { conn })
    }

    pub fn create_tracked_profile(
        &mut self,
        profile: &TrackedSearchProfile,
    ) -> anyhow::Result<i64> {
        self.conn.execute(
            r#"
            INSERT INTO tracked_search_profiles (
                slug, label, search_text, category_id, cat_ids, sort_column, sort_descending,
                page_size, use_buyer_prefs, search_closed_auctions, closed_days_back,
                enabled, schedule_every_hours, last_run_at, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
            "#,
            params![
                profile.slug,
                profile.label,
                profile.search_text,
                profile.category_id,
                profile.cat_ids,
                profile.sort_column,
                i64::from(profile.sort_descending),
                i64::from(profile.page_size),
                i64::from(profile.use_buyer_prefs),
                i64::from(profile.search_closed_auctions),
                i64::from(profile.closed_days_back),
                i64::from(profile.enabled),
                profile.schedule_every_hours.map(i64::from),
                profile.last_run_at.map(|ts| ts.to_rfc3339()),
                profile.created_at.to_rfc3339(),
                profile.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_tracked_profiles(&self) -> anyhow::Result<Vec<TrackedSearchProfile>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, slug, label, search_text, category_id, cat_ids, sort_column,
                   sort_descending, page_size, use_buyer_prefs, search_closed_auctions,
                   closed_days_back, enabled, schedule_every_hours, last_run_at, created_at, updated_at
            FROM tracked_search_profiles
            ORDER BY slug ASC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            let last_run_at: Option<String> = row.get(14)?;
            let created_at: String = row.get(15)?;
            let updated_at: String = row.get(16)?;
            let last_run_at = match last_run_at {
                Some(value) => Some(
                    DateTime::parse_from_rfc3339(&value)
                        .map_err(|err| {
                            rusqlite::Error::FromSqlConversionFailure(
                                14,
                                rusqlite::types::Type::Text,
                                Box::new(err),
                            )
                        })?
                        .with_timezone(&Utc),
                ),
                None => None,
            };
            let created_at = DateTime::parse_from_rfc3339(&created_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        15,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            let updated_at = DateTime::parse_from_rfc3339(&updated_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        16,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            Ok(TrackedSearchProfile {
                id: row.get(0)?,
                slug: row.get(1)?,
                label: row.get(2)?,
                search_text: row.get(3)?,
                category_id: row.get(4)?,
                cat_ids: row.get(5)?,
                sort_column: row.get(6)?,
                sort_descending: row.get(7)?,
                page_size: row.get::<_, i64>(8)? as u32,
                use_buyer_prefs: row.get(9)?,
                search_closed_auctions: row.get(10)?,
                closed_days_back: row.get::<_, i64>(11)? as u32,
                enabled: row.get(12)?,
                schedule_every_hours: row.get::<_, Option<i64>>(13)?.map(|v| v as u32),
                last_run_at,
                created_at,
                updated_at,
            })
        })?;
        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row?);
        }
        Ok(profiles)
    }

    pub fn get_tracked_profile_by_slug(
        &self,
        slug: &str,
    ) -> anyhow::Result<Option<TrackedSearchProfile>> {
        Ok(self
            .list_tracked_profiles()?
            .into_iter()
            .find(|profile| profile.slug == slug))
    }

    pub fn set_profile_schedule(
        &mut self,
        slug: &str,
        every_hours: Option<u32>,
    ) -> anyhow::Result<bool> {
        let changed = self.conn.execute(
            "UPDATE tracked_search_profiles SET schedule_every_hours = ?1, updated_at = ?2 WHERE slug = ?3",
            params![every_hours.map(i64::from), Utc::now().to_rfc3339(), slug],
        )?;
        Ok(changed > 0)
    }

    pub fn due_tracked_profiles(
        &self,
        now: DateTime<Utc>,
    ) -> anyhow::Result<Vec<TrackedSearchProfile>> {
        let profiles = self.list_tracked_profiles()?;
        Ok(profiles
            .into_iter()
            .filter(|profile| profile.enabled)
            .filter(|profile| match profile.schedule_every_hours {
                None => false,
                Some(hours) => match profile.last_run_at {
                    None => true,
                    Some(last) => last + chrono::Duration::hours(hours as i64) <= now,
                },
            })
            .collect())
    }

    pub fn sync_search_items(
        &mut self,
        search_text: &str,
        page: u32,
        page_size: u32,
        observed_at: DateTime<Utc>,
        items: &[SearchItem],
    ) -> anyhow::Result<SyncSummary> {
        self.sync_search_items_internal(None, search_text, page, page_size, observed_at, items)
    }

    pub fn sync_search_items_for_profile(
        &mut self,
        profile_id: i64,
        search_text: &str,
        page: u32,
        page_size: u32,
        observed_at: DateTime<Utc>,
        items: &[SearchItem],
    ) -> anyhow::Result<SyncSummary> {
        self.sync_search_items_internal(
            Some(profile_id),
            search_text,
            page,
            page_size,
            observed_at,
            items,
        )
    }

    fn sync_search_items_internal(
        &mut self,
        profile_id: Option<i64>,
        search_text: &str,
        page: u32,
        page_size: u32,
        observed_at: DateTime<Utc>,
        items: &[SearchItem],
    ) -> anyhow::Result<SyncSummary> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO search_runs (profile_id, search_text, page, page_size, result_count, started_at, completed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                profile_id,
                search_text,
                i64::from(page),
                i64::from(page_size),
                items.len() as i64,
                observed_at.to_rfc3339(),
                observed_at.to_rfc3339(),
            ],
        )?;
        let run_id = tx.last_insert_rowid();

        let mut inserted_items = 0usize;
        for item in items {
            let already_exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM items WHERE item_id = ?1)",
                params![item.item_id],
                |row| row.get(0),
            )?;
            let record = ItemRecord::from_search_item(item, observed_at)?;
            tx.execute(
                r#"
                INSERT INTO items (
                    item_id, title, seller_id, category_name, current_price, minimum_bid,
                    buy_now_price, num_bids, shipping_price, image_url, listing_type,
                    end_time, raw_json, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                ON CONFLICT(item_id) DO UPDATE SET
                    title=excluded.title,
                    seller_id=excluded.seller_id,
                    category_name=excluded.category_name,
                    current_price=excluded.current_price,
                    minimum_bid=excluded.minimum_bid,
                    buy_now_price=excluded.buy_now_price,
                    num_bids=excluded.num_bids,
                    shipping_price=excluded.shipping_price,
                    image_url=excluded.image_url,
                    listing_type=excluded.listing_type,
                    end_time=excluded.end_time,
                    raw_json=excluded.raw_json,
                    updated_at=excluded.updated_at
                "#,
                params![
                    record.item_id,
                    record.title,
                    record.seller_id,
                    record.category_name,
                    record.current_price,
                    record.minimum_bid,
                    record.buy_now_price,
                    record.num_bids,
                    record.shipping_price,
                    record.image_url,
                    record.listing_type,
                    record.end_time,
                    record.raw_json,
                    record.updated_at.to_rfc3339(),
                ],
            )?;
            if !already_exists {
                inserted_items += 1;
            }

            tx.execute(
                r#"
                INSERT INTO observations (
                    run_id, search_text, item_id, observed_at, current_price, num_bids, end_time, raw_json
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                params![
                    run_id,
                    search_text,
                    item.item_id,
                    observed_at.to_rfc3339(),
                    item.current_price,
                    item.num_bids,
                    item.end_time,
                    serde_json::to_string(item)?,
                ],
            )?;
        }

        tx.commit()?;
        if let Some(profile_id) = profile_id {
            self.conn.execute(
                "UPDATE tracked_search_profiles SET last_run_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![observed_at.to_rfc3339(), profile_id],
            )?;
        }

        Ok(SyncSummary {
            inserted_items,
            recorded_observations: items.len(),
            run_id,
        })
    }

    pub fn sync_item_detail(
        &mut self,
        fetched_at: DateTime<Utc>,
        detail: &ItemDetail,
    ) -> anyhow::Result<DetailSyncSummary> {
        let tx = self.conn.transaction()?;
        let record = ItemDetailRecord::from_item_detail(detail, fetched_at)?;
        let bid_entries = BidHistoryEntryRecord::from_item_detail(detail, fetched_at)?;

        tx.execute(
            r#"
            INSERT INTO items (
                item_id, title, seller_id, category_name, current_price, minimum_bid,
                buy_now_price, num_bids, shipping_price, image_url, listing_type,
                end_time, raw_json, updated_at
            ) VALUES (?1, ?2, NULL, NULL, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?10, ?11)
            ON CONFLICT(item_id) DO UPDATE SET
                title=excluded.title,
                current_price=excluded.current_price,
                minimum_bid=excluded.minimum_bid,
                buy_now_price=excluded.buy_now_price,
                num_bids=excluded.num_bids,
                shipping_price=excluded.shipping_price,
                image_url=excluded.image_url,
                end_time=excluded.end_time,
                raw_json=excluded.raw_json,
                updated_at=excluded.updated_at
            "#,
            params![
                record.item_id,
                record.title,
                record.current_price,
                record.minimum_bid,
                record.buy_now_price,
                record.number_of_bids,
                record.default_shipping_price,
                record.image_url_string,
                record.end_time,
                record.raw_json,
                record.fetched_at.to_rfc3339(),
            ],
        )?;

        tx.execute(
            r#"
            INSERT INTO item_detail_snapshots (
                item_id, fetched_at, title, description, current_price, minimum_bid,
                buy_now_price, number_of_bids, default_shipping_price, seller_company_name,
                end_time, image_url_string, raw_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            "#,
            params![
                record.item_id,
                record.fetched_at.to_rfc3339(),
                record.title,
                record.description,
                record.current_price,
                record.minimum_bid,
                record.buy_now_price,
                record.number_of_bids,
                record.default_shipping_price,
                record.seller_company_name,
                record.end_time,
                record.image_url_string,
                record.raw_json,
            ],
        )?;
        let snapshot_id = tx.last_insert_rowid();

        for entry in bid_entries {
            tx.execute(
                r#"
                INSERT INTO bid_history_entries (
                    snapshot_id, item_id, fetched_at, auction_closed, amount, bidder_name,
                    bid_time, quantity, quantity_won, buy_now, ordinal
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                "#,
                params![
                    snapshot_id,
                    entry.item_id,
                    entry.fetched_at.to_rfc3339(),
                    entry.auction_closed.map(i64::from),
                    entry.amount,
                    entry.bidder_name,
                    entry.bid_time,
                    entry.quantity,
                    entry.quantity_won,
                    entry.buy_now.map(i64::from),
                    entry.ordinal as i64,
                ],
            )?;
        }
        tx.commit()?;

        Ok(DetailSyncSummary {
            item_id: detail.item_id,
            snapshot_id,
        })
    }

    pub fn list_items(&self) -> anyhow::Result<Vec<ItemRecord>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT item_id, title, current_price, num_bids, minimum_bid, buy_now_price,
                   image_url, end_time, seller_id, category_name, listing_type,
                   shipping_price, raw_json, updated_at
            FROM items
            ORDER BY updated_at DESC, item_id DESC
            "#,
        )?;

        let rows = stmt.query_map([], |row| {
            let updated_at: String = row.get(13)?;
            let updated_at = DateTime::parse_from_rfc3339(&updated_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        13,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            Ok(ItemRecord {
                item_id: row.get(0)?,
                title: row.get(1)?,
                current_price: row.get(2)?,
                num_bids: row.get(3)?,
                minimum_bid: row.get(4)?,
                buy_now_price: row.get(5)?,
                image_url: row.get(6)?,
                end_time: row.get(7)?,
                seller_id: row.get(8)?,
                category_name: row.get(9)?,
                listing_type: row.get(10)?,
                shipping_price: row.get(11)?,
                raw_json: row.get(12)?,
                updated_at,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn list_profile_runs(&self, slug: &str, limit: u32) -> anyhow::Result<Vec<ProfileRunRow>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT sr.id, sr.profile_id, p.slug, sr.page, sr.page_size, sr.result_count, sr.completed_at
            FROM search_runs sr
            JOIN tracked_search_profiles p ON p.id = sr.profile_id
            WHERE p.slug = ?1
            ORDER BY sr.completed_at DESC, sr.id DESC
            LIMIT ?2
            "#,
        )?;
        let rows = stmt.query_map(params![slug, i64::from(limit)], |row| {
            let completed_at: String = row.get(6)?;
            let completed_at = DateTime::parse_from_rfc3339(&completed_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        6,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            Ok(ProfileRunRow {
                run_id: row.get(0)?,
                profile_id: row.get(1)?,
                profile_slug: row.get(2)?,
                page: row.get::<_, i64>(3)? as u32,
                page_size: row.get::<_, i64>(4)? as u32,
                result_count: row.get::<_, i64>(5)? as u32,
                completed_at,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn upsert_watchlist_entry(
        &mut self,
        item_id: i64,
        notes: Option<&str>,
        now: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        self.conn.execute(
            r#"
            INSERT INTO watchlist_entries (item_id, notes, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(item_id) DO UPDATE SET
                notes=excluded.notes,
                updated_at=excluded.updated_at
            "#,
            params![item_id, notes, now.to_rfc3339(), now.to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn remove_watchlist_entry(&mut self, item_id: i64) -> anyhow::Result<bool> {
        let changed = self.conn.execute(
            "DELETE FROM watchlist_entries WHERE item_id = ?1",
            params![item_id],
        )?;
        Ok(changed > 0)
    }

    pub fn list_watchlist_entries(&self) -> anyhow::Result<Vec<WatchlistEntryRow>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT w.item_id, i.title, i.current_price, i.num_bids, w.notes, w.created_at, w.updated_at
            FROM watchlist_entries w
            JOIN items i ON i.item_id = w.item_id
            ORDER BY w.updated_at DESC, w.item_id DESC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            let created_at: String = row.get(5)?;
            let updated_at: String = row.get(6)?;
            let created_at = DateTime::parse_from_rfc3339(&created_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        5,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            let updated_at = DateTime::parse_from_rfc3339(&updated_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        6,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            Ok(WatchlistEntryRow {
                item_id: row.get(0)?,
                title: row.get(1)?,
                current_price: row.get(2)?,
                num_bids: row.get(3)?,
                notes: row.get(4)?,
                created_at,
                updated_at,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn watchlist_summaries(&self) -> anyhow::Result<Vec<WatchlistSummaryRow>> {
        let entries = self.list_watchlist_entries()?;
        let mut summaries = Vec::new();
        for entry in entries {
            let mut stmt = self.conn.prepare(
                r#"
                SELECT observed_at, current_price, num_bids
                FROM observations
                WHERE item_id = ?1
                ORDER BY observed_at ASC, id ASC
                "#,
            )?;
            let rows = stmt.query_map(params![entry.item_id], |row| {
                let observed_at: String = row.get(0)?;
                let observed_at = DateTime::parse_from_rfc3339(&observed_at)
                    .map_err(|err| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(err),
                        )
                    })?
                    .with_timezone(&Utc);
                Ok((
                    observed_at,
                    row.get::<_, Option<f64>>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            })?;
            let mut points = Vec::new();
            for row in rows {
                points.push(row?);
            }
            let first = points.first().cloned();
            let latest = points.last().cloned();
            let price_delta = match (
                first.as_ref().and_then(|p| p.1),
                latest.as_ref().and_then(|p| p.1),
            ) {
                (Some(a), Some(b)) => Some(b - a),
                _ => None,
            };
            let bid_delta = match (
                first.as_ref().and_then(|p| p.2),
                latest.as_ref().and_then(|p| p.2),
            ) {
                (Some(a), Some(b)) => Some(b - a),
                _ => None,
            };
            summaries.push(WatchlistSummaryRow {
                item_id: entry.item_id,
                title: entry.title,
                notes: entry.notes,
                first_observed_at: first.as_ref().map(|p| p.0),
                latest_observed_at: latest.as_ref().map(|p| p.0),
                first_price: first.as_ref().and_then(|p| p.1),
                latest_price: latest.as_ref().and_then(|p| p.1),
                price_delta,
                first_num_bids: first.as_ref().and_then(|p| p.2),
                latest_num_bids: latest.as_ref().and_then(|p| p.2),
                bid_delta,
            });
        }
        Ok(summaries)
    }

    pub fn watchlist_item_ids(&self) -> anyhow::Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT item_id
            FROM watchlist_entries
            ORDER BY updated_at DESC, item_id DESC
            "#,
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn watchlist_review(&self) -> anyhow::Result<Vec<WatchlistReviewRow>> {
        let summaries = self.watchlist_summaries()?;
        let mut out = Vec::new();
        for summary in summaries {
            let latest_detail: Option<(String, ItemDetail)> = self
                .conn
                .query_row(
                    r#"
                    SELECT fetched_at, title, description, current_price, minimum_bid, buy_now_price,
                           number_of_bids, default_shipping_price, seller_company_name,
                           end_time, image_url_string, raw_json
                    FROM item_detail_snapshots
                    WHERE item_id = ?1
                    ORDER BY fetched_at DESC, id DESC
                    LIMIT 1
                    "#,
                    params![summary.item_id],
                    |db_row| {
                        let raw: String = db_row.get(11)?;
                        let raw: Value = serde_json::from_str(&raw).map_err(|err| {
                            rusqlite::Error::FromSqlConversionFailure(
                                11,
                                rusqlite::types::Type::Text,
                                Box::new(err),
                            )
                        })?;
                        Ok((
                            db_row.get(0)?,
                            ItemDetail {
                                item_id: summary.item_id,
                                title: db_row.get(1)?,
                                description: db_row.get(2)?,
                                current_price: db_row.get(3)?,
                                minimum_bid: db_row.get(4)?,
                                buy_now_price: db_row.get(5)?,
                                number_of_bids: db_row.get(6)?,
                                default_shipping_price: db_row.get(7)?,
                                seller_company_name: db_row.get(8)?,
                                end_time: db_row.get(9)?,
                                image_url_string: db_row.get(10)?,
                                bid_summary: Vec::new(),
                                auction_closed: None,
                                raw,
                            },
                        ))
                    },
                )
                .optional()?;

            let latest_detail_fetched_at = latest_detail
                .as_ref()
                .map(|(fetched_at, _)| DateTime::parse_from_rfc3339(fetched_at))
                .transpose()?
                .map(|dt| dt.with_timezone(&Utc));
            let specs = latest_detail
                .as_ref()
                .map(|(_, detail)| ComputerSpecs::from_item_detail(detail));

            out.push(WatchlistReviewRow {
                item_id: summary.item_id,
                title: summary.title,
                watch_notes: summary.notes,
                first_observed_at: summary.first_observed_at,
                latest_observed_at: summary.latest_observed_at,
                first_price: summary.first_price,
                latest_price: summary.latest_price,
                price_delta: summary.price_delta,
                first_num_bids: summary.first_num_bids,
                latest_num_bids: summary.latest_num_bids,
                bid_delta: summary.bid_delta,
                latest_detail_fetched_at,
                cpu_model: specs.as_ref().and_then(|specs| specs.cpu_model.clone()),
                ram_gb: specs.as_ref().and_then(|specs| specs.ram_gb),
                storage_gb: specs.as_ref().and_then(|specs| specs.storage_gb),
                storage_kind: specs.as_ref().and_then(|specs| specs.storage_kind.clone()),
                os: specs.as_ref().and_then(|specs| specs.os.clone()),
                form_factor: specs.as_ref().and_then(|specs| specs.form_factor.clone()),
            });
        }
        Ok(out)
    }

    pub fn latest_computer_specs(&self, item_id: i64) -> anyhow::Result<Option<ComputerSpecs>> {
        let detail = self.conn.query_row(
            r#"
            SELECT item_id, title, description, current_price, minimum_bid, buy_now_price,
                   number_of_bids, default_shipping_price, seller_company_name,
                   end_time, image_url_string, raw_json
            FROM item_detail_snapshots
            WHERE item_id = ?1
            ORDER BY fetched_at DESC, id DESC
            LIMIT 1
            "#,
            params![item_id],
            |row| {
                let raw: String = row.get(11)?;
                let raw: Value = serde_json::from_str(&raw).map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        11,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?;
                Ok(ItemDetail {
                    item_id: row.get(0)?,
                    title: row.get(1)?,
                    description: row.get(2)?,
                    current_price: row.get(3)?,
                    minimum_bid: row.get(4)?,
                    buy_now_price: row.get(5)?,
                    number_of_bids: row.get(6)?,
                    default_shipping_price: row.get(7)?,
                    seller_company_name: row.get(8)?,
                    end_time: row.get(9)?,
                    image_url_string: row.get(10)?,
                    bid_summary: Vec::new(),
                    auction_closed: None,
                    raw,
                })
            },
        );
        match detail {
            Ok(detail) => Ok(Some(ComputerSpecs::from_item_detail(&detail))),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    pub fn latest_profile_items(
        &self,
        slug: &str,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileItemRow>> {
        let latest_run: (i64, i64) = self.conn.query_row(
            r#"
            SELECT sr.id, sr.profile_id
            FROM search_runs sr
            JOIN tracked_search_profiles p ON p.id = sr.profile_id
            WHERE p.slug = ?1
            ORDER BY sr.completed_at DESC, sr.id DESC
            LIMIT 1
            "#,
            params![slug],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        self.profile_items_for_run_with_first_seen(latest_run.0, latest_run.1, keyword, limit)
    }

    pub fn latest_profile_review(
        &self,
        slug: &str,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileReviewRow>> {
        let rows = self.latest_profile_items(slug, keyword, limit)?;
        let mut out = Vec::new();
        for row in rows {
            let watch_notes: Option<String> = self
                .conn
                .query_row(
                    "SELECT notes FROM watchlist_entries WHERE item_id = ?1",
                    params![row.item_id],
                    |db_row| db_row.get(0),
                )
                .optional()?;

            let latest_detail: Option<(String, ItemDetail)> = self
                .conn
                .query_row(
                    r#"
                    SELECT fetched_at, title, description, current_price, minimum_bid, buy_now_price,
                           number_of_bids, default_shipping_price, seller_company_name,
                           end_time, image_url_string, raw_json
                    FROM item_detail_snapshots
                    WHERE item_id = ?1
                    ORDER BY fetched_at DESC, id DESC
                    LIMIT 1
                    "#,
                    params![row.item_id],
                    |db_row| {
                        let raw: String = db_row.get(11)?;
                        let raw: Value = serde_json::from_str(&raw).map_err(|err| {
                            rusqlite::Error::FromSqlConversionFailure(
                                11,
                                rusqlite::types::Type::Text,
                                Box::new(err),
                            )
                        })?;
                        Ok((
                            db_row.get(0)?,
                            ItemDetail {
                                item_id: row.item_id,
                                title: db_row.get(1)?,
                                description: db_row.get(2)?,
                                current_price: db_row.get(3)?,
                                minimum_bid: db_row.get(4)?,
                                buy_now_price: db_row.get(5)?,
                                number_of_bids: db_row.get(6)?,
                                default_shipping_price: db_row.get(7)?,
                                seller_company_name: db_row.get(8)?,
                                end_time: db_row.get(9)?,
                                image_url_string: db_row.get(10)?,
                                bid_summary: Vec::new(),
                                auction_closed: None,
                                raw,
                            },
                        ))
                    },
                )
                .optional()?;

            let latest_detail_fetched_at = latest_detail
                .as_ref()
                .map(|(fetched_at, _)| DateTime::parse_from_rfc3339(fetched_at))
                .transpose()?
                .map(|dt| dt.with_timezone(&Utc));
            let specs = latest_detail
                .as_ref()
                .map(|(_, detail)| ComputerSpecs::from_item_detail(detail));

            out.push(ProfileReviewRow {
                run_id: row.run_id,
                item_id: row.item_id,
                title: row.title,
                current_price: row.current_price,
                num_bids: row.num_bids,
                end_time: row.end_time,
                first_seen_in_profile: row.first_seen_in_profile,
                watched: watch_notes.is_some(),
                watch_notes,
                latest_detail_fetched_at,
                cpu_model: specs.as_ref().and_then(|specs| specs.cpu_model.clone()),
                ram_gb: specs.as_ref().and_then(|specs| specs.ram_gb),
                storage_gb: specs.as_ref().and_then(|specs| specs.storage_gb),
                storage_kind: specs.as_ref().and_then(|specs| specs.storage_kind.clone()),
                os: specs.as_ref().and_then(|specs| specs.os.clone()),
                form_factor: specs.as_ref().and_then(|specs| specs.form_factor.clone()),
            });
        }
        Ok(out)
    }

    pub fn latest_profile_diff(
        &self,
        slug: &str,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Option<ProfileDiff>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT sr.id
            FROM search_runs sr
            JOIN tracked_search_profiles p ON p.id = sr.profile_id
            WHERE p.slug = ?1
            ORDER BY sr.completed_at DESC, sr.id DESC
            LIMIT 2
            "#,
        )?;
        let mut rows = stmt.query(params![slug])?;
        let latest_run_id: i64 = match rows.next()? {
            Some(row) => row.get(0)?,
            None => return Ok(None),
        };
        let previous_run_id: i64 = match rows.next()? {
            Some(row) => row.get(0)?,
            None => return Ok(None),
        };

        let latest_rows = self.profile_items_for_run(latest_run_id, keyword, limit)?;
        let previous_rows = self.profile_items_for_run(previous_run_id, keyword, limit)?;

        let mut latest_map = std::collections::BTreeMap::new();
        for row in latest_rows {
            latest_map.insert(row.item_id, row);
        }
        let mut previous_map = std::collections::BTreeMap::new();
        for row in previous_rows {
            previous_map.insert(row.item_id, row);
        }

        let mut new_items = Vec::new();
        let mut disappeared_items = Vec::new();
        let mut price_changed_items = Vec::new();
        let mut bid_count_changed_items = Vec::new();

        for (item_id, latest) in &latest_map {
            match previous_map.get(item_id) {
                None => new_items.push(ProfileDeltaRow {
                    item_id: *item_id,
                    title: latest.title.clone(),
                    previous_price: None,
                    latest_price: latest.current_price,
                    previous_num_bids: None,
                    latest_num_bids: latest.num_bids,
                    previous_end_time: None,
                    latest_end_time: latest.end_time.clone(),
                }),
                Some(previous) => {
                    if latest.current_price != previous.current_price {
                        price_changed_items.push(ProfileDeltaRow {
                            item_id: *item_id,
                            title: latest.title.clone(),
                            previous_price: previous.current_price,
                            latest_price: latest.current_price,
                            previous_num_bids: previous.num_bids,
                            latest_num_bids: latest.num_bids,
                            previous_end_time: previous.end_time.clone(),
                            latest_end_time: latest.end_time.clone(),
                        });
                    }
                    if latest.num_bids != previous.num_bids {
                        bid_count_changed_items.push(ProfileDeltaRow {
                            item_id: *item_id,
                            title: latest.title.clone(),
                            previous_price: previous.current_price,
                            latest_price: latest.current_price,
                            previous_num_bids: previous.num_bids,
                            latest_num_bids: latest.num_bids,
                            previous_end_time: previous.end_time.clone(),
                            latest_end_time: latest.end_time.clone(),
                        });
                    }
                }
            }
        }

        for (item_id, previous) in &previous_map {
            if !latest_map.contains_key(item_id) {
                disappeared_items.push(ProfileDeltaRow {
                    item_id: *item_id,
                    title: previous.title.clone(),
                    previous_price: previous.current_price,
                    latest_price: None,
                    previous_num_bids: previous.num_bids,
                    latest_num_bids: None,
                    previous_end_time: previous.end_time.clone(),
                    latest_end_time: None,
                });
            }
        }

        Ok(Some(ProfileDiff {
            profile_slug: slug.to_string(),
            latest_run_id,
            previous_run_id,
            new_items,
            disappeared_items,
            price_changed_items,
            bid_count_changed_items,
        }))
    }

    fn profile_items_for_run_with_first_seen(
        &self,
        run_id: i64,
        profile_id: i64,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileItemRow>> {
        let needle = keyword.map(|k| format!("%{}%", k.to_lowercase()));
        let sql = if needle.is_some() {
            r#"
            SELECT o.run_id, o.item_id, i.title, o.current_price, o.num_bids, o.end_time,
                   NOT EXISTS (
                       SELECT 1
                       FROM observations prior_o
                       JOIN search_runs prior_sr ON prior_sr.id = prior_o.run_id
                       WHERE prior_sr.profile_id = ?2
                         AND prior_o.item_id = o.item_id
                         AND prior_sr.id < ?1
                   ) as first_seen_in_profile
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            WHERE o.run_id = ?1
              AND (LOWER(i.title) LIKE ?3 OR LOWER(o.raw_json) LIKE ?3)
            ORDER BY o.num_bids DESC, o.current_price DESC, o.item_id DESC
            LIMIT ?4
            "#
        } else {
            r#"
            SELECT o.run_id, o.item_id, i.title, o.current_price, o.num_bids, o.end_time,
                   NOT EXISTS (
                       SELECT 1
                       FROM observations prior_o
                       JOIN search_runs prior_sr ON prior_sr.id = prior_o.run_id
                       WHERE prior_sr.profile_id = ?2
                         AND prior_o.item_id = o.item_id
                         AND prior_sr.id < ?1
                   ) as first_seen_in_profile
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            WHERE o.run_id = ?1
            ORDER BY o.num_bids DESC, o.current_price DESC, o.item_id DESC
            LIMIT ?3
            "#
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mapper = |row: &rusqlite::Row<'_>| {
            Ok(ProfileItemRow {
                run_id: row.get(0)?,
                item_id: row.get(1)?,
                title: row.get(2)?,
                current_price: row.get(3)?,
                num_bids: row.get(4)?,
                end_time: row.get(5)?,
                first_seen_in_profile: row.get(6)?,
            })
        };
        let mut out = Vec::new();
        if let Some(needle) = needle {
            let rows = stmt.query_map(
                params![run_id, profile_id, needle, i64::from(limit)],
                mapper,
            )?;
            for row in rows {
                out.push(row?);
            }
        } else {
            let rows = stmt.query_map(params![run_id, profile_id, i64::from(limit)], mapper)?;
            for row in rows {
                out.push(row?);
            }
        }
        Ok(out)
    }

    fn profile_items_for_run(
        &self,
        run_id: i64,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileItemRow>> {
        let needle = keyword.map(|k| format!("%{}%", k.to_lowercase()));
        let sql = if needle.is_some() {
            r#"
            SELECT o.run_id, o.item_id, i.title, o.current_price, o.num_bids, o.end_time, 0
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            WHERE o.run_id = ?1
              AND (LOWER(i.title) LIKE ?2 OR LOWER(o.raw_json) LIKE ?2)
            ORDER BY o.num_bids DESC, o.current_price DESC, o.item_id DESC
            LIMIT ?3
            "#
        } else {
            r#"
            SELECT o.run_id, o.item_id, i.title, o.current_price, o.num_bids, o.end_time, 0
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            WHERE o.run_id = ?1
            ORDER BY o.num_bids DESC, o.current_price DESC, o.item_id DESC
            LIMIT ?2
            "#
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mapper = |row: &rusqlite::Row<'_>| {
            Ok(ProfileItemRow {
                run_id: row.get(0)?,
                item_id: row.get(1)?,
                title: row.get(2)?,
                current_price: row.get(3)?,
                num_bids: row.get(4)?,
                end_time: row.get(5)?,
                first_seen_in_profile: false,
            })
        };
        let mut out = Vec::new();
        if let Some(needle) = needle {
            let rows = stmt.query_map(params![run_id, needle, i64::from(limit)], mapper)?;
            for row in rows {
                out.push(row?);
            }
        } else {
            let rows = stmt.query_map(params![run_id, i64::from(limit)], mapper)?;
            for row in rows {
                out.push(row?);
            }
        }
        Ok(out)
    }

    pub fn latest_bid_history(
        &self,
        item_id: i64,
        limit: u32,
    ) -> anyhow::Result<Vec<BidHistoryRow>> {
        let snapshot_id: i64 = match self.conn.query_row(
            "SELECT id FROM item_detail_snapshots WHERE item_id = ?1 ORDER BY fetched_at DESC, id DESC LIMIT 1",
            params![item_id],
            |row| row.get(0),
        ) {
            Ok(id) => id,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(Vec::new()),
            Err(err) => return Err(err.into()),
        };

        let mut stmt = self.conn.prepare(
            r#"
            SELECT snapshot_id, item_id, fetched_at, auction_closed, amount, bidder_name,
                   bid_time, quantity, quantity_won, buy_now, ordinal
            FROM bid_history_entries
            WHERE snapshot_id = ?1
            ORDER BY ordinal ASC
            LIMIT ?2
            "#,
        )?;

        let rows = stmt.query_map(params![snapshot_id, i64::from(limit)], |row| {
            let fetched_at: String = row.get(2)?;
            let fetched_at = DateTime::parse_from_rfc3339(&fetched_at)
                .map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        2,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?
                .with_timezone(&Utc);
            Ok(BidHistoryRow {
                snapshot_id: row.get(0)?,
                item_id: row.get(1)?,
                fetched_at,
                auction_closed: row.get(3)?,
                amount: row.get(4)?,
                bidder_name: row.get(5)?,
                bid_time: row.get(6)?,
                quantity: row.get(7)?,
                quantity_won: row.get(8)?,
                buy_now: row.get(9)?,
                ordinal: row.get(10)?,
            })
        })?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn latest_bid_history_diff(&self, item_id: i64) -> anyhow::Result<Option<BidHistoryDiff>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, number_of_bids, current_price
            FROM item_detail_snapshots
            WHERE item_id = ?1
            ORDER BY fetched_at DESC, id DESC
            LIMIT 2
            "#,
        )?;
        let mut rows = stmt.query(params![item_id])?;

        let latest = match rows.next()? {
            Some(row) => (
                row.get::<_, i64>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<f64>>(2)?,
            ),
            None => return Ok(None),
        };
        let previous = match rows.next()? {
            Some(row) => (
                row.get::<_, i64>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<f64>>(2)?,
            ),
            None => return Ok(None),
        };

        let latest_count = latest.1.unwrap_or_else(|| {
            self.conn
                .query_row(
                    "SELECT COUNT(*) FROM bid_history_entries WHERE snapshot_id = ?1",
                    params![latest.0],
                    |row| row.get(0),
                )
                .unwrap_or(0)
        });
        let previous_count = previous.1.unwrap_or_else(|| {
            self.conn
                .query_row(
                    "SELECT COUNT(*) FROM bid_history_entries WHERE snapshot_id = ?1",
                    params![previous.0],
                    |row| row.get(0),
                )
                .unwrap_or(0)
        });

        Ok(Some(BidHistoryDiff {
            item_id,
            latest_snapshot_id: latest.0,
            previous_snapshot_id: previous.0,
            latest_bid_count: latest_count,
            previous_bid_count: previous_count,
            new_bid_count: latest_count.saturating_sub(previous_count),
            latest_current_price: latest.2,
            previous_current_price: previous.2,
        }))
    }
}

pub struct ApiClient {
    http: Client,
    base_url: String,
}

impl ApiClient {
    pub fn new() -> anyhow::Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("sgw/0.1 (+https://github.com/syphrpunk/goodwill-hunting)")
            .build()?;
        Ok(Self {
            http,
            base_url: "https://buyerapi.shopgoodwill.com".to_string(),
        })
    }

    pub fn search(&self, query: &SearchQuery) -> anyhow::Result<Vec<SearchItem>> {
        let response = self
            .http
            .post(format!("{}{}", self.base_url, "/api/Search/ItemListing"))
            .json(query)
            .send()?
            .error_for_status()?;
        let envelope: SearchResponseEnvelope = response.json()?;
        Ok(envelope.search_results.items)
    }

    pub fn item_detail(&self, item_id: i64) -> anyhow::Result<ItemDetail> {
        let value: Value = self
            .http
            .get(format!(
                "{}{}/{}",
                self.base_url, "/api/ItemDetail/GetItemDetailModelByItemId", item_id
            ))
            .send()?
            .error_for_status()?
            .json()?;
        ItemDetail::from_value(value)
    }
}

pub fn default_db_path() -> String {
    "sgw.db".to_string()
}

pub fn search_url() -> &'static str {
    SEARCH_URL
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_item() -> SearchItem {
        SearchItem {
            item_id: 271987397,
            title: "Lenovo ThinkPad T14 Gen 2".to_string(),
            current_price: Some(100.0),
            num_bids: Some(12),
            minimum_bid: Some(101.0),
            buy_now_price: None,
            image_url: Some("https://example.test/image.jpg".to_string()),
            end_time: Some("2026-08-05T12:34:56Z".to_string()),
            seller_id: Some(339),
            category_name: Some("Computers".to_string()),
            listing_type: Some(1),
            shipping_price: Some(14.95),
        }
    }

    fn sample_detail() -> ItemDetail {
        ItemDetail {
            item_id: 271987397,
            title: "Lenovo ThinkPad T14 Gen 2".to_string(),
            description: Some("Business laptop with TrackPoint".to_string()),
            current_price: Some(100.0),
            minimum_bid: Some(101.0),
            buy_now_price: Some(0.0),
            number_of_bids: Some(12),
            default_shipping_price: Some(14.95),
            seller_company_name: Some("Seattle Goodwill".to_string()),
            end_time: Some("2026-08-05T12:34:56Z".to_string()),
            image_url_string: Some("https://example.test/detail.jpg".to_string()),
            bid_summary: vec![
                BidHistoryEntry {
                    amount: Some(100.0),
                    bidder_name: Some("a****4".to_string()),
                    time: Some("2026-08-05T12:30:00.000".to_string()),
                    quantity: Some(1),
                    quantity_won: Some(1),
                    buy_now: Some(false),
                },
                BidHistoryEntry {
                    amount: Some(99.0),
                    bidder_name: Some("b****7".to_string()),
                    time: Some("2026-08-05T12:00:00.000".to_string()),
                    quantity: Some(1),
                    quantity_won: Some(0),
                    buy_now: Some(false),
                },
            ],
            auction_closed: Some(true),
            raw: serde_json::json!({
                "itemId": 271987397,
                "title": "Lenovo ThinkPad T14 Gen 2",
                "description": "Business laptop with TrackPoint",
                "bidHistory": {
                    "auctionClosed": true,
                    "bidSummary": [
                        {"amount": 100.0, "bidderName": "a****4", "time": "2026-08-05T12:30:00.000", "quantity": 1, "quantityWon": 1, "buyNow": false},
                        {"amount": 99.0, "bidderName": "b****7", "time": "2026-08-05T12:00:00.000", "quantity": 1, "quantityWon": 0, "buyNow": false}
                    ]
                }
            }),
        }
    }

    fn sample_detail_with_new_leading_bid() -> ItemDetail {
        let mut detail = sample_detail();
        detail.current_price = Some(105.0);
        detail.number_of_bids = Some(13);
        detail.bid_summary.insert(
            0,
            BidHistoryEntry {
                amount: Some(105.0),
                bidder_name: Some("z****1".to_string()),
                time: Some("2026-08-05T12:35:00.000".to_string()),
                quantity: Some(1),
                quantity_won: Some(1),
                buy_now: Some(false),
            },
        );
        detail
    }

    fn sample_profile() -> TrackedSearchProfile {
        TrackedSearchProfile {
            id: 1,
            slug: "computers-electronics-new".to_string(),
            label: "Computers & Electronics / Newly Listed".to_string(),
            search_text: String::new(),
            category_id: 7,
            cat_ids: "0,-1,7".to_string(),
            sort_column: "1".to_string(),
            sort_descending: true,
            page_size: 40,
            use_buyer_prefs: true,
            search_closed_auctions: false,
            closed_days_back: 0,
            enabled: true,
            schedule_every_hours: None,
            last_run_at: None,
            created_at: Utc.with_ymd_and_hms(2026, 8, 3, 12, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 8, 3, 12, 0, 0).unwrap(),
        }
    }

    fn sample_optiplex_item() -> SearchItem {
        SearchItem {
            item_id: 271978024,
            title: "Dell OptiPlex 3090".to_string(),
            current_price: Some(141.0),
            num_bids: Some(20),
            minimum_bid: Some(142.0),
            buy_now_price: None,
            image_url: Some("https://example.test/optiplex.jpg".to_string()),
            end_time: Some("2026-08-03T23:39:00Z".to_string()),
            seller_id: Some(43),
            category_name: Some("Computers".to_string()),
            listing_type: Some(1),
            shipping_price: Some(24.95),
        }
    }

    fn sample_item_with_changes() -> SearchItem {
        SearchItem {
            current_price: Some(125.0),
            num_bids: Some(15),
            minimum_bid: Some(126.0),
            ..sample_item()
        }
    }

    fn sample_specs_detail() -> ItemDetail {
        ItemDetail {
            title: "Dell OptiPlex 3090 Micro Desktop".to_string(),
            description: Some(
                "Intel Core i5-10500T processor, 16GB RAM, 512GB SSD, Windows 11 Pro installed."
                    .to_string(),
            ),
            ..sample_detail()
        }
    }

    #[test]
    fn search_query_matches_documented_general_search_defaults() {
        let query = SearchQuery::for_term("thinkpad", 2, 40);

        assert_eq!(query.search_text, "thinkpad");
        assert_eq!(query.page, "2");
        assert_eq!(query.page_size, "40");
        assert_eq!(query.sort_column, "1");
        assert_eq!(query.sort_descending, "false");
        assert_eq!(query.search_pickup_only, "false");
        assert_eq!(query.search_no_pickup_only, "false");
        assert_eq!(query.search_closed_auctions, "false");
    }

    #[test]
    fn closed_search_query_requests_closed_auctions_with_days_back() {
        let query = SearchQuery::for_closed_term("thinkpad", 3, 25, 7, "8/3/2026");

        assert_eq!(query.search_text, "thinkpad");
        assert_eq!(query.page, "3");
        assert_eq!(query.page_size, "25");
        assert_eq!(query.search_closed_auctions, "true");
        assert_eq!(query.closed_auction_days_back, "7");
        assert_eq!(query.closed_auction_ending_date, "8/3/2026");
    }

    #[test]
    fn tracked_search_profile_builds_newly_listed_category_query() {
        let query = sample_profile().to_query(1);

        assert_eq!(query.search_text, "");
        assert_eq!(query.category_id, 7);
        assert_eq!(query.cat_ids, "0,-1,7");
        assert_eq!(query.sort_column, "1");
        assert_eq!(query.sort_descending, "true");
        assert_eq!(query.page_size, "40");
        assert_eq!(query.use_buyer_prefs, "true");
    }

    #[test]
    fn normalization_preserves_core_listing_fields_and_raw_json() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let record = ItemRecord::from_search_item(&sample_item(), observed_at).unwrap();

        assert_eq!(record.item_id, 271987397);
        assert_eq!(record.title, "Lenovo ThinkPad T14 Gen 2");
        assert_eq!(record.current_price, Some(100.0));
        assert_eq!(record.num_bids, Some(12));
        assert!(record.raw_json.contains("Lenovo ThinkPad T14 Gen 2"));
        assert_eq!(record.updated_at, observed_at);
    }

    #[test]
    fn sqlite_sync_persists_items_observations_and_run() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let mut store = Store::open(":memory:").unwrap();
        let items = vec![sample_item()];

        let summary = store
            .sync_search_items("thinkpad", 1, 40, observed_at, &items)
            .unwrap();
        let listed = store.list_items().unwrap();

        assert_eq!(summary.inserted_items, 1);
        assert_eq!(summary.recorded_observations, 1);
        assert!(summary.run_id > 0);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].item_id, 271987397);
    }

    #[test]
    fn tracked_search_profile_round_trips_in_sqlite() {
        let mut store = Store::open(":memory:").unwrap();
        let profile = sample_profile();

        let profile_id = store.create_tracked_profile(&profile).unwrap();
        let profiles = store.list_tracked_profiles().unwrap();

        assert!(profile_id > 0);
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].slug, "computers-electronics-new");
        assert_eq!(profiles[0].category_id, 7);
        assert_eq!(profiles[0].cat_ids, "0,-1,7");
        assert_eq!(profiles[0].schedule_every_hours, None);
        assert_eq!(profiles[0].last_run_at, None);
    }

    #[test]
    fn tracked_profile_schedule_updates_and_due_selection_work() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.schedule_every_hours = Some(4);
        profile.last_run_at = Some(Utc.with_ymd_and_hms(2026, 8, 3, 0, 0, 0).unwrap());
        store.create_tracked_profile(&profile).unwrap();

        let changed = store
            .set_profile_schedule("computers-electronics-new", Some(2))
            .unwrap();
        let due = store
            .due_tracked_profiles(Utc.with_ymd_and_hms(2026, 8, 3, 3, 0, 1).unwrap())
            .unwrap();

        assert!(changed);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].slug, "computers-electronics-new");
        assert_eq!(due[0].schedule_every_hours, Some(2));
    }

    #[test]
    fn profile_sync_marks_last_run_at() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        store
            .sync_search_items_for_profile(profile_id, "", 1, 40, observed_at, &[sample_item()])
            .unwrap();

        let refreshed = store
            .get_tracked_profile_by_slug("computers-electronics-new")
            .unwrap()
            .unwrap();

        assert_eq!(refreshed.last_run_at, Some(observed_at));
    }

    #[test]
    fn repeated_sync_counts_new_inserts_accurately() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let mut store = Store::open(":memory:").unwrap();
        let items = vec![sample_item()];

        let first = store
            .sync_search_items("thinkpad", 1, 40, observed_at, &items)
            .unwrap();
        let second = store
            .sync_search_items("thinkpad", 1, 40, observed_at, &items)
            .unwrap();

        let observation_count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM observations", [], |row| row.get(0))
            .unwrap();

        assert_eq!(first.inserted_items, 1);
        assert_eq!(second.inserted_items, 0);
        assert_eq!(second.recorded_observations, 1);
        assert_eq!(observation_count, 2);
    }

    #[test]
    fn profile_backed_sync_records_profile_id_on_search_run() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let items = vec![sample_item()];

        let summary = store
            .sync_search_items_for_profile(profile_id, "", 1, 40, observed_at, &items)
            .unwrap();
        let recorded_profile_id: i64 = store
            .conn
            .query_row(
                "SELECT profile_id FROM search_runs WHERE id = ?1",
                params![summary.run_id],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(recorded_profile_id, profile_id);
    }

    #[test]
    fn tracked_profile_runs_list_recent_runs() {
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 10, 11).unwrap();

        store
            .sync_search_items_for_profile(profile_id, "", 1, 40, t1, &[sample_item()])
            .unwrap();
        store
            .sync_search_items_for_profile(profile_id, "", 2, 40, t2, &[sample_optiplex_item()])
            .unwrap();

        let runs = store
            .list_profile_runs("computers-electronics-new", 10)
            .unwrap();

        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].page, 2);
        assert_eq!(runs[0].result_count, 1);
        assert_eq!(runs[1].page, 1);
    }

    #[test]
    fn latest_profile_items_can_be_filtered_and_mark_first_seen() {
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 10, 11).unwrap();

        store
            .sync_search_items_for_profile(profile_id, "", 1, 40, t1, &[sample_item()])
            .unwrap();
        store
            .sync_search_items_for_profile(
                profile_id,
                "",
                1,
                40,
                t2,
                &[sample_item(), sample_optiplex_item()],
            )
            .unwrap();

        let rows = store
            .latest_profile_items("computers-electronics-new", Some("optiplex"), 10)
            .unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].item_id, 271978024);
        assert!(rows[0].first_seen_in_profile);
    }

    #[test]
    fn latest_profile_diff_reports_new_disappeared_and_changed_items() {
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 10, 11).unwrap();

        store
            .sync_search_items_for_profile(
                profile_id,
                "",
                1,
                40,
                t1,
                &[sample_item(), sample_optiplex_item()],
            )
            .unwrap();
        store
            .sync_search_items_for_profile(profile_id, "", 1, 40, t2, &[sample_item_with_changes()])
            .unwrap();

        let diff = store
            .latest_profile_diff("computers-electronics-new", None, 20)
            .unwrap()
            .unwrap();

        assert_eq!(diff.new_items.len(), 0);
        assert_eq!(diff.disappeared_items.len(), 1);
        assert_eq!(diff.disappeared_items[0].item_id, 271978024);
        assert_eq!(diff.price_changed_items.len(), 1);
        assert_eq!(diff.price_changed_items[0].item_id, 271987397);
        assert_eq!(diff.price_changed_items[0].previous_price, Some(100.0));
        assert_eq!(diff.price_changed_items[0].latest_price, Some(125.0));
        assert_eq!(diff.bid_count_changed_items.len(), 1);
        assert_eq!(diff.bid_count_changed_items[0].previous_num_bids, Some(12));
        assert_eq!(diff.bid_count_changed_items[0].latest_num_bids, Some(15));
    }

    #[test]
    fn latest_profile_diff_can_be_keyword_narrowed() {
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 10, 11).unwrap();

        store
            .sync_search_items_for_profile(profile_id, "", 1, 40, t1, &[sample_item()])
            .unwrap();
        store
            .sync_search_items_for_profile(profile_id, "", 1, 40, t2, &[sample_optiplex_item()])
            .unwrap();

        let diff = store
            .latest_profile_diff("computers-electronics-new", Some("optiplex"), 20)
            .unwrap()
            .unwrap();

        assert_eq!(diff.new_items.len(), 1);
        assert_eq!(diff.new_items[0].item_id, 271978024);
        assert_eq!(diff.disappeared_items.len(), 0);
        assert_eq!(diff.price_changed_items.len(), 0);
        assert_eq!(diff.bid_count_changed_items.len(), 0);
    }

    #[test]
    fn watchlist_entries_round_trip_and_preserve_notes() {
        let mut store = Store::open(":memory:").unwrap();
        let now = Utc.with_ymd_and_hms(2026, 8, 4, 1, 2, 3).unwrap();
        store
            .sync_search_items("thinkpad", 1, 40, now, &[sample_item()])
            .unwrap();

        store
            .upsert_watchlist_entry(271987397, Some("possible daily driver"), now)
            .unwrap();

        let rows = store.list_watchlist_entries().unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].item_id, 271987397);
        assert_eq!(rows[0].title, "Lenovo ThinkPad T14 Gen 2");
        assert_eq!(rows[0].notes.as_deref(), Some("possible daily driver"));
    }

    #[test]
    fn watchlist_entry_updates_notes_and_can_be_removed() {
        let mut store = Store::open(":memory:").unwrap();
        let now = Utc.with_ymd_and_hms(2026, 8, 4, 1, 2, 3).unwrap();
        store
            .sync_search_items("thinkpad", 1, 40, now, &[sample_item()])
            .unwrap();

        store
            .upsert_watchlist_entry(271987397, Some("first note"), now)
            .unwrap();
        store
            .upsert_watchlist_entry(271987397, Some("updated note"), now)
            .unwrap();
        let removed = store.remove_watchlist_entry(271987397).unwrap();

        assert!(removed);
        assert!(store.list_watchlist_entries().unwrap().is_empty());
    }

    #[test]
    fn watchlist_time_series_summaries_report_price_and_bid_deltas() {
        let mut store = Store::open(":memory:").unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 8, 4, 1, 2, 3).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 4, 5, 2, 3).unwrap();
        store
            .sync_search_items("thinkpad", 1, 40, t1, &[sample_item()])
            .unwrap();
        store
            .sync_search_items("thinkpad", 1, 40, t2, &[sample_item_with_changes()])
            .unwrap();
        store
            .upsert_watchlist_entry(271987397, Some("watch closely"), t2)
            .unwrap();

        let rows = store.watchlist_summaries().unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].item_id, 271987397);
        assert_eq!(rows[0].first_price, Some(100.0));
        assert_eq!(rows[0].latest_price, Some(125.0));
        assert_eq!(rows[0].price_delta, Some(25.0));
        assert_eq!(rows[0].first_num_bids, Some(12));
        assert_eq!(rows[0].latest_num_bids, Some(15));
        assert_eq!(rows[0].bid_delta, Some(3));
    }

    #[test]
    fn watchlist_item_ids_return_latest_manual_selection_order() {
        let mut store = Store::open(":memory:").unwrap();
        let now = Utc.with_ymd_and_hms(2026, 8, 4, 6, 0, 0).unwrap();
        let later = Utc.with_ymd_and_hms(2026, 8, 4, 6, 5, 0).unwrap();
        store
            .sync_search_items(
                "mixed",
                1,
                40,
                now,
                &[sample_item(), sample_optiplex_item()],
            )
            .unwrap();
        store
            .upsert_watchlist_entry(271987397, Some("first"), now)
            .unwrap();
        store
            .upsert_watchlist_entry(271978024, Some("second"), later)
            .unwrap();

        let item_ids = store.watchlist_item_ids().unwrap();

        assert_eq!(item_ids, vec![271978024, 271987397]);
    }

    #[test]
    fn latest_profile_review_enriches_items_with_watch_and_specs() {
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 4, 7, 0, 0).unwrap();
        let fetched_at = Utc.with_ymd_and_hms(2026, 8, 4, 7, 5, 0).unwrap();

        store
            .sync_search_items_for_profile(
                profile_id,
                "",
                1,
                40,
                observed_at,
                &[sample_item(), sample_optiplex_item()],
            )
            .unwrap();
        store
            .upsert_watchlist_entry(271987397, Some("daily driver candidate"), fetched_at)
            .unwrap();
        store
            .sync_item_detail(fetched_at, &sample_specs_detail())
            .unwrap();

        let rows = store
            .latest_profile_review("computers-electronics-new", None, 10)
            .unwrap();

        assert_eq!(rows.len(), 2);
        let thinkpad = rows.iter().find(|row| row.item_id == 271987397).unwrap();
        assert!(thinkpad.watched);
        assert_eq!(
            thinkpad.watch_notes.as_deref(),
            Some("daily driver candidate")
        );
        assert_eq!(thinkpad.cpu_model.as_deref(), Some("Intel Core i5-10500T"));
        assert_eq!(thinkpad.ram_gb, Some(16));
        assert_eq!(thinkpad.storage_gb, Some(512));
        assert_eq!(thinkpad.storage_kind.as_deref(), Some("SSD"));
        assert_eq!(thinkpad.os.as_deref(), Some("Windows 11 Pro"));
        assert_eq!(thinkpad.form_factor.as_deref(), Some("Micro Desktop"));

        let optiplex = rows.iter().find(|row| row.item_id == 271978024).unwrap();
        assert!(!optiplex.watched);
        assert_eq!(optiplex.watch_notes, None);
        assert_eq!(optiplex.cpu_model, None);
    }

    #[test]
    fn watchlist_review_combines_summary_and_latest_specs() {
        let mut store = Store::open(":memory:").unwrap();
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 4, 8, 0, 0).unwrap();
        let later_observed_at = Utc.with_ymd_and_hms(2026, 8, 4, 9, 0, 0).unwrap();
        let fetched_at = Utc.with_ymd_and_hms(2026, 8, 4, 9, 5, 0).unwrap();

        store
            .sync_search_items("thinkpad", 1, 40, observed_at, &[sample_item()])
            .unwrap();
        store
            .sync_search_items(
                "thinkpad",
                1,
                40,
                later_observed_at,
                &[sample_item_with_changes()],
            )
            .unwrap();
        store
            .upsert_watchlist_entry(271987397, Some("watch review seed"), fetched_at)
            .unwrap();
        store
            .sync_item_detail(fetched_at, &sample_specs_detail())
            .unwrap();

        let rows = store.watchlist_review().unwrap();

        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.item_id, 271987397);
        assert_eq!(row.watch_notes.as_deref(), Some("watch review seed"));
        assert_eq!(row.price_delta, Some(25.0));
        assert_eq!(row.bid_delta, Some(3));
        assert_eq!(row.cpu_model.as_deref(), Some("Intel Core i5-10500T"));
        assert_eq!(row.ram_gb, Some(16));
        assert_eq!(row.storage_gb, Some(512));
        assert_eq!(row.storage_kind.as_deref(), Some("SSD"));
        assert_eq!(row.os.as_deref(), Some("Windows 11 Pro"));
        assert_eq!(row.form_factor.as_deref(), Some("Micro Desktop"));
    }

    #[test]
    fn computer_specs_extract_core_hardware_fields() {
        let specs = ComputerSpecs::from_item_detail(&sample_specs_detail());

        assert_eq!(specs.cpu_model.as_deref(), Some("Intel Core i5-10500T"));
        assert_eq!(specs.ram_gb, Some(16));
        assert_eq!(specs.storage_gb, Some(512));
        assert_eq!(specs.storage_kind.as_deref(), Some("SSD"));
        assert_eq!(specs.os.as_deref(), Some("Windows 11 Pro"));
        assert!(specs.form_factor.as_deref() == Some("Micro Desktop"));
    }

    #[test]
    fn detail_record_preserves_detail_fields_and_raw_json() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 10, 11, 12).unwrap();
        let record = ItemDetailRecord::from_item_detail(&sample_detail(), observed_at).unwrap();

        assert_eq!(record.item_id, 271987397);
        assert_eq!(record.title, "Lenovo ThinkPad T14 Gen 2");
        assert_eq!(
            record.description.as_deref(),
            Some("Business laptop with TrackPoint")
        );
        assert_eq!(record.number_of_bids, Some(12));
        assert!(record.raw_json.contains("TrackPoint"));
        assert_eq!(record.fetched_at, observed_at);
    }

    #[test]
    fn bid_history_entries_preserve_summary_fields() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 10, 11, 12).unwrap();
        let detail = sample_detail();
        let entries = BidHistoryEntryRecord::from_item_detail(&detail, observed_at).unwrap();

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].item_id, 271987397);
        assert_eq!(entries[0].amount, Some(100.0));
        assert_eq!(entries[0].bidder_name.as_deref(), Some("a****4"));
        assert_eq!(entries[0].quantity_won, Some(1));
        assert_eq!(entries[0].auction_closed, Some(true));
        assert_eq!(entries[0].fetched_at, observed_at);
    }

    #[test]
    fn sqlite_detail_sync_persists_snapshot_and_updates_item() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 10, 11, 12).unwrap();
        let mut store = Store::open(":memory:").unwrap();

        let summary = store
            .sync_item_detail(observed_at, &sample_detail())
            .unwrap();

        let detail_count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM item_detail_snapshots", [], |row| {
                row.get(0)
            })
            .unwrap();
        let bid_count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM bid_history_entries", [], |row| {
                row.get(0)
            })
            .unwrap();
        let item = store.list_items().unwrap();

        assert_eq!(summary.item_id, 271987397);
        assert_eq!(summary.snapshot_id, 1);
        assert_eq!(detail_count, 1);
        assert_eq!(bid_count, 2);
        assert_eq!(item.len(), 1);
        assert_eq!(item[0].title, "Lenovo ThinkPad T14 Gen 2");
    }

    #[test]
    fn latest_bid_history_returns_newest_snapshot_entries() {
        let t1 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 11, 12).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 12, 12).unwrap();
        let mut store = Store::open(":memory:").unwrap();

        store.sync_item_detail(t1, &sample_detail()).unwrap();
        store
            .sync_item_detail(t2, &sample_detail_with_new_leading_bid())
            .unwrap();

        let rows = store.latest_bid_history(271987397, 3).unwrap();

        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].snapshot_id, 2);
        assert_eq!(rows[0].amount, Some(105.0));
        assert_eq!(rows[0].bidder_name.as_deref(), Some("z****1"));
        assert_eq!(rows[1].snapshot_id, 2);
    }

    #[test]
    fn latest_bid_history_diff_reports_delta_between_snapshots() {
        let t1 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 11, 12).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 8, 3, 10, 12, 12).unwrap();
        let mut store = Store::open(":memory:").unwrap();

        store.sync_item_detail(t1, &sample_detail()).unwrap();
        store
            .sync_item_detail(t2, &sample_detail_with_new_leading_bid())
            .unwrap();

        let diff = store.latest_bid_history_diff(271987397).unwrap().unwrap();

        assert_eq!(diff.item_id, 271987397);
        assert_eq!(diff.latest_snapshot_id, 2);
        assert_eq!(diff.previous_snapshot_id, 1);
        assert_eq!(diff.latest_bid_count, 13);
        assert_eq!(diff.previous_bid_count, 12);
        assert_eq!(diff.new_bid_count, 1);
        assert_eq!(diff.latest_current_price, Some(105.0));
        assert_eq!(diff.previous_current_price, Some(100.0));
    }

    #[test]
    fn sync_is_atomic_when_observation_insert_fails() {
        let observed_at = Utc.with_ymd_and_hms(2026, 8, 3, 9, 10, 11).unwrap();
        let mut store = Store::open(":memory:").unwrap();
        let items = vec![sample_item()];

        store
            .conn
            .execute_batch(
                r#"
            CREATE TRIGGER fail_observation_insert
            BEFORE INSERT ON observations
            WHEN NEW.item_id = 271987397
            BEGIN
                SELECT RAISE(ABORT, 'boom');
            END;
            "#,
            )
            .unwrap();

        let err = store
            .sync_search_items("thinkpad", 1, 40, observed_at, &items)
            .unwrap_err();
        assert!(err.to_string().contains("boom"));

        let item_count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))
            .unwrap();
        let observation_count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM observations", [], |row| row.get(0))
            .unwrap();
        let run_count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM search_runs", [], |row| row.get(0))
            .unwrap();

        assert_eq!(item_count, 0);
        assert_eq!(observation_count, 0);
        assert_eq!(run_count, 0);
    }
}
