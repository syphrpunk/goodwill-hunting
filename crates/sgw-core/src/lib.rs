use chrono::{DateTime, Utc};
use reqwest::blocking::Client;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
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

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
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
                search_text TEXT NOT NULL,
                item_id INTEGER NOT NULL,
                observed_at TEXT NOT NULL,
                current_price REAL,
                num_bids INTEGER,
                end_time TEXT,
                raw_json TEXT NOT NULL,
                FOREIGN KEY (item_id) REFERENCES items(item_id)
            );
            CREATE INDEX IF NOT EXISTS idx_observations_item_id ON observations(item_id);
            CREATE INDEX IF NOT EXISTS idx_observations_search_text ON observations(search_text);
            CREATE TABLE IF NOT EXISTS search_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                search_text TEXT NOT NULL,
                page INTEGER NOT NULL,
                page_size INTEGER NOT NULL,
                result_count INTEGER NOT NULL,
                started_at TEXT NOT NULL,
                completed_at TEXT NOT NULL
            );
            "#,
        )?;
        Ok(Self { conn })
    }

    pub fn sync_search_items(
        &mut self,
        search_text: &str,
        page: u32,
        page_size: u32,
        observed_at: DateTime<Utc>,
        items: &[SearchItem],
    ) -> anyhow::Result<SyncSummary> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO search_runs (search_text, page, page_size, result_count, started_at, completed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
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
                    search_text, item_id, observed_at, current_price, num_bids, end_time, raw_json
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                "#,
                params![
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

        Ok(SyncSummary {
            inserted_items,
            recorded_observations: items.len(),
            run_id,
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
}

pub struct ApiClient {
    http: Client,
    base_url: String,
}

impl ApiClient {
    pub fn new() -> anyhow::Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("sgw/0.1 (+https://github.com/syphrpunk/slop-god-willing)")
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
