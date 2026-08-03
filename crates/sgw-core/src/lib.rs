use chrono::{DateTime, Utc};
use reqwest::blocking::Client;
use rusqlite::{Connection, params};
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
