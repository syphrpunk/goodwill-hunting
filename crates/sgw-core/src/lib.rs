use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use regex::Regex;
use reqwest::blocking::Client;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

const SEARCH_URL: &str = "https://buyerapi.shopgoodwill.com/api/Search/ItemListing";

/// Runs for the same profile completed within this window are one collection pass.
const SYNC_BATCH_WINDOW_SECS: i64 = 900;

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
    /// `all` requires every search-text token in the title; `any` accepts one.
    /// `any` suits terms like `ring camera`, where titles say `Spotlight Cam`.
    pub relevance_mode: String,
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
            image_url_string: wire
                .image_url_string
                .as_deref()
                .and_then(|raw| compose_detail_image_url(&value, raw)),
            bid_summary: bid_history
                .as_ref()
                .map(|bh| bh.bid_summary.clone())
                .unwrap_or_default(),
            auction_closed: bid_history.and_then(|bh| bh.auction_closed),
            raw: value,
        })
    }
}

/// Compose a usable image URL from the detail payload.
///
/// `imageUrlString` is a `;`-separated list of host-relative paths such as
/// `19\\Items\\2026-11-16\\abc.jpeg`, and `imageServer` carries the host. Without
/// composing them the stored URL has no scheme or host and never loads.
fn compose_detail_image_url(raw: &Value, image_field: &str) -> Option<String> {
    let server = raw
        .get("imageServer")
        .and_then(Value::as_str)
        .filter(|server| !server.trim().is_empty())
        .unwrap_or("https://shopgoodwillimages.azureedge.net/production/")
        .trim_end_matches('/')
        .to_string();
    let segment = image_field
        .split(';')
        .map(str::trim)
        .find(|segment| !segment.is_empty())?;
    if segment.starts_with("http://") || segment.starts_with("https://") {
        return Some(segment.to_string());
    }
    Some(format!(
        "{server}/{}",
        segment.trim_start_matches('/').replace('\\', "/")
    ))
}

impl ItemDetail {
    /// Every image for this item, composed into absolute URLs in gallery order.
    pub fn image_urls(&self) -> Vec<String> {
        let gallery = self
            .raw
            .get("imageUrlString")
            .and_then(Value::as_str)
            .unwrap_or("");
        let server = self
            .raw
            .get("imageServer")
            .and_then(Value::as_str)
            .filter(|server| !server.trim().is_empty())
            .unwrap_or("https://shopgoodwillimages.azureedge.net/production/");
        let mut urls: Vec<String> = Vec::new();
        for segment in gallery.split(';').map(str::trim) {
            if segment.is_empty() {
                continue;
            }
            let url = if segment.starts_with("http://") || segment.starts_with("https://") {
                segment.to_string()
            } else {
                format!(
                    "{}/{}",
                    server.trim_end_matches('/'),
                    segment.trim_start_matches('/').replace('\\', "/")
                )
            };
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
        if urls.is_empty()
            && let Some(single) = self.image_url_string.clone()
        {
            urls.push(single);
        }
        urls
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
    pub ignored: bool,
    pub ignore_reason: Option<String>,
    pub latest_detail_fetched_at: Option<DateTime<Utc>>,
    /// Mined attributes from the title, plus the description when a detail
    /// snapshot exists. Always present; may be title-only.
    pub specs: ItemSpecs,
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

/// Everything one item view needs: current state, newest detail snapshot, mined
/// specs, gallery, bid history, and watch/ignore state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemReviewDetail {
    pub item_id: i64,
    pub title: String,
    pub item_url: String,
    pub category_name: Option<String>,
    pub current_price: Option<f64>,
    pub minimum_bid: Option<f64>,
    pub buy_now_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub shipping_price: Option<f64>,
    pub seller_id: Option<i64>,
    pub seller_company_name: Option<String>,
    pub listing_type: Option<i64>,
    pub fixed_price: bool,
    pub end_time: Option<String>,
    pub end_epoch_ms: Option<i64>,
    pub image_urls: Vec<String>,
    pub description: Option<String>,
    pub latest_detail_fetched_at: Option<DateTime<Utc>>,
    pub specs: ItemSpecs,
    pub bid_history: Vec<BidHistoryRow>,
    pub bid_history_diff: Option<BidHistoryDiff>,
    pub watched: bool,
    pub watch_notes: Option<String>,
    pub ignored: bool,
    pub ignore_reason: Option<String>,
    /// Tracked profiles whose collection passes include this item.
    pub profiles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IgnoredItemRow {
    pub item_id: i64,
    pub title: String,
    pub image_url: Option<String>,
    pub current_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub end_time: Option<String>,
    pub end_epoch_ms: Option<i64>,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attribute {
    pub label: String,
    pub value: String,
}

impl Attribute {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Best-effort attribute sheet mined from an item's title and description.
///
/// ShopGoodwill exposes no structured spec fields, so everything here is regex
/// mining over the free text. Every field is optional and the UI must tolerate
/// partial sheets; `description_available` tells the caller whether the mining
/// saw a description at all (i.e. whether a detail snapshot exists).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemSpecs {
    pub brand: Option<String>,
    pub model: Option<String>,
    pub vram_gb: Option<u32>,
    pub memory_gb: Option<u32>,
    pub memory_kind: Option<String>,
    pub storage_gb: Option<u32>,
    pub storage_kind: Option<String>,
    pub cpu_model: Option<String>,
    pub os: Option<String>,
    pub form_factor: Option<String>,
    pub megapixels: Option<f32>,
    pub optical_zoom: Option<u32>,
    pub resolution: Option<String>,
    pub connectivity: Vec<String>,
    pub condition: Option<String>,
    pub part_number: Option<String>,
    /// Bare capacity tokens such as `2 GB`, `512GB`, `1 TB` found anywhere.
    pub capacities: Vec<String>,
    /// Labeled `Label: value` pairs mined from the description.
    pub notes: Vec<Attribute>,
    /// Display-ready chips (`VRAM 2 GB`, `Memory Size 2 GB`, ...) in priority order.
    pub chips: Vec<Attribute>,
    pub description_available: bool,
}

const BRANDS: &[&str] = &[
    "EVGA",
    "NVIDIA",
    "AMD",
    "Intel",
    "Lenovo",
    "Dell",
    "HP",
    "ASUS",
    "MSI",
    "Gigabyte",
    "Zotac",
    "Sapphire",
    "XFX",
    "PowerColor",
    "VisionTek",
    "PNY",
    "Palit",
    "Gainward",
    "HIS",
    "ASRock",
    "Biostar",
    "Foxconn",
    "Sony",
    "Canon",
    "Nikon",
    "Fujifilm",
    "Panasonic",
    "Shure",
    "Rode",
    "Audio-Technica",
    "Sennheiser",
    "Zoom",
    "Logitech",
    "Elgato",
    "HyperX",
    "Blue",
    "Hikvision",
    "Dahua",
    "Axis",
    "PTZOptics",
    "TP-Link",
    "Reolink",
    "Amcrest",
    "Anker",
    "Samsung",
    "Apple",
    "LG",
    "Brother",
    "Cisco",
    "Netgear",
    "Ubiquiti",
    "Supermicro",
    "Western Digital",
    "Seagate",
    "SanDisk",
    "Corsair",
    "Kingston",
    "Crucial",
    "Thermaltake",
    "NZXT",
    "Cooler Master",
    "Be Quiet",
    "AverMedia",
    "Blackmagic",
    "Aruba",
    "Fortinet",
    "Mikrotik",
    "Synology",
    "QNAP",
];

const CONNECTIVITY: &[&str] = &[
    "HDMI",
    "DisplayPort",
    "DVI",
    "VGA",
    "USB-C",
    "USB 3.1",
    "USB 3.0",
    "USB 2.0",
    "Micro USB",
    "Thunderbolt",
    "XLR",
    "3.5mm",
    "RCA",
    "Ethernet",
    "RJ45",
    "Bluetooth",
    "Wi-Fi",
    "PCIe",
    "AGP",
    "SATA",
    "NVMe",
    "SD Card",
    "BNC",
    "S-Video",
    "Component",
    "Composite",
    "PoE",
    "TRS",
    "RJ11",
];

const NOTE_LABELS: &[&str] = &[
    "Memory Size",
    "Memory",
    "Capacity",
    "Interface",
    "Model",
    "Part Number",
    "Part No",
    "Dimensions",
    "Weight",
    "Color",
    "Connectivity",
    "Ports",
    "Power",
    "Voltage",
    "Resolution",
    "Lens",
    "Zoom",
    "Frequency",
    "Impedance",
    "Type",
    "Size",
    "Material",
    "Compatibility",
    "Speed",
    "Wattage",
    "Focal Length",
    "Aperture",
    "Sensor",
    "Processor",
    "Chipset",
    "Form Factor",
    "Operating System",
    "Storage",
    "RAM",
    "Socket",
    "Cores",
    "Threads",
];

impl ItemSpecs {
    pub fn from_item_detail(detail: &ItemDetail) -> Self {
        let description = detail.description.as_deref().unwrap_or("");
        let keywords = detail
            .raw
            .get("keyWords")
            .and_then(Value::as_str)
            .unwrap_or("");
        let part_number = detail
            .raw
            .get("itemPartNumber")
            .and_then(Value::as_str)
            .unwrap_or("");
        Self::mine(&detail.title, description, keywords, part_number)
    }

    /// Mine an attribute sheet from free text. Empty `description` yields a
    /// title-only sheet, which is what rows without a detail snapshot get.
    pub fn mine(title: &str, description: &str, keywords: &str, api_part_number: &str) -> Self {
        let description = strip_markup(description);
        let title = strip_markup(title);
        let combined = format!("{title}\n{description}");
        let combined_lower = combined.to_lowercase();
        let gpu_context = re(r"(?i)\b(gpu|graphics card|video card|geforce|radeon|vram)\b")
            .ok()
            .map(|re| re.is_match(&title))
            .unwrap_or(false);

        let first_u32 = |pattern: &str| -> Option<u32> {
            let re = re(pattern).ok()?;
            let caps = re.captures(&combined)?;
            caps.get(1)?.as_str().parse::<u32>().ok()
        };
        let first_f32 = |pattern: &str| -> Option<f32> {
            let re = re(pattern).ok()?;
            let caps = re.captures(&combined)?;
            caps.get(1)?.as_str().parse::<f32>().ok()
        };

        let memory_kind = re(r"(?i)\b(GDDR\d[ZX]?|HBM\d?|LPDDR\d)\b")
            .ok()
            .and_then(|re| re.find(&combined).map(|m| m.as_str().to_uppercase()))
            .or_else(|| {
                re(r"(?i)\b(DDR[345])\b")
                    .ok()
                    .and_then(|re| re.find(&combined).map(|m| m.as_str().to_uppercase()))
            });

        let vram_gb = first_u32(r"(?i)\b(\d{1,3})\s?GB\s*(?:of\s*)?(?:GDDR\d[ZX]?|HBM\d?|VRAM)\b")
            .or_else(|| {
                first_u32(r"(?i)\b(?:memory\s*size|vram|video\s*memory)\s*[:=]?\s*(\d{1,3})\s?GB")
            })
            .or_else(|| {
                if gpu_context {
                    first_u32(r"(?i)\b(\d{1,3})\s?GB\b")
                } else {
                    None
                }
            });

        let explicit_ram = re(r"(?i)\bram\b")
            .ok()
            .map(|re| re.is_match(&combined))
            .unwrap_or(false);
        let mut memory_gb = first_u32(r"(?i)\b(\d{1,3})\s?GB\s*(?:of\s*)?RAM\b")
            .or_else(|| first_u32(r"(?i)\bRAM\s*[:=]?\s*(\d{1,3})\s?GB"))
            .or_else(|| {
                if gpu_context {
                    None
                } else {
                    first_u32(r"(?i)\b(\d{1,3})\s?GB\s*(?:DDR[345])\b")
                }
            });

        let storage_pair = re(r"(?i)\b(\d{2,4})\s?(GB|TB)\s*(SSD|HDD|NVMe|SATA|M\.2|eMMC)\b")
            .ok()
            .and_then(|re| {
                let caps = re.captures(&combined)?;
                let size = caps.get(1)?.as_str().parse::<u32>().ok()?;
                let unit = caps.get(2)?.as_str().to_uppercase();
                let kind = caps.get(3)?.as_str().to_uppercase();
                Some((if unit == "TB" { size * 1024 } else { size }, kind))
            })
            .or_else(|| {
                let re =
                    re(r"(?i)\b(?:storage|hard\s*drive|hdd)\s*[:=]?\s*(\d{2,4})\s?(GB|TB)").ok()?;
                let caps = re.captures(&combined)?;
                let size = caps.get(1)?.as_str().parse::<u32>().ok()?;
                let unit = caps.get(2)?.as_str().to_uppercase();
                Some((
                    if unit == "TB" { size * 1024 } else { size },
                    "STORAGE".to_string(),
                ))
            });

        let cpu_model = re(
            r"(?i)(Intel Core i[3579][- ]?[A-Z0-9]{2,6}|AMD Ryzen [3579] [A-Z0-9]{3,6}|Apple M[1-9] (?:Pro|Max|Ultra)?|Xeon [A-Z0-9-]{3,10})",
        )
        .ok()
        .and_then(|re| re.find(&combined).map(|m| clean_ws(m.as_str())));

        let os = re(
            r"(?i)\b(Windows\s+1[01](?:\s+Pro|\s+Home)?|Windows\s+10\s+Pro|Ubuntu|Linux|Chrome ?OS|macOS(?:\s+\w+)?|Android)\b",
        )
        .ok()
        .and_then(|re| re.find(&combined).map(|m| clean_ws(m.as_str())));

        let form_factor = re(
            r"(?i)\b(Micro Desktop|Mini PC|Micro Form Factor|SFF|Small Form Factor|Desktop|Tower|Rackmount|Laptop|Notebook|All-in-One|All in One|Handheld)\b",
        )
        .ok()
        .and_then(|re| re.find(&title).or_else(|| re.find(&combined)).map(|m| {
            if m.as_str().eq_ignore_ascii_case("sff") {
                "SFF".to_string()
            } else {
                clean_ws(m.as_str())
            }
        }));

        let megapixels =
            first_f32(r"(?i)\b(\d{1,2}(?:\.\d{1,2})?)\s?(?:MP|megapixels?|megapixel)\b");
        let optical_zoom = first_u32(r"(?i)\b(\d{1,2})\s?x\s*(?:optical|zoom)")
            .or_else(|| first_u32(r"(?i)optical\s*zoom[^0-9]{0,12}(\d{1,2})"))
            .or_else(|| first_u32(r"(?i)\b(\d{1,2})\s?x\s*zoom"));
        let resolution = re(r"(?i)\b(4K|UHD|2160p|1440p|2K|1080p|720p|480p)\b")
            .ok()
            .and_then(|re| re.find(&combined).map(|m| clean_ws(m.as_str())))
            .or_else(|| {
                re(r"(?i)\b(\d{3,4})\s?x\s?(\d{3,4})\b")
                    .ok()
                    .and_then(|re| {
                        let caps = re.captures(&combined)?;
                        Some(format!(
                            "{}x{}",
                            caps.get(1)?.as_str(),
                            caps.get(2)?.as_str()
                        ))
                    })
            });

        let connectivity = CONNECTIVITY
            .iter()
            .filter(|token| {
                combined_lower.contains(&token.to_lowercase())
                    && re(&token_pattern(token))
                        .map(|pattern| pattern.is_match(&combined))
                        .unwrap_or(false)
            })
            .map(|token| token.to_string())
            .collect::<Vec<_>>();

        let condition = detect_condition(&combined);

        let title_lower = title.to_lowercase();
        let brand = BRANDS
            .iter()
            .filter(|brand| title_lower.contains(&brand.to_lowercase()))
            .filter_map(|brand| {
                re(&format!(r"(?i)\b{}\b", brand))
                    .ok()
                    .and_then(|pattern| pattern.find(&title).map(|m| (m.start(), *brand)))
            })
            .min_by_key(|(position, _)| *position)
            .map(|(_, brand)| brand)
            .map(|brand| brand.to_string())
            .or_else(|| {
                keywords
                    .split(',')
                    .map(str::trim)
                    .find(|token| {
                        !token.is_empty() && BRANDS.iter().any(|b| b.eq_ignore_ascii_case(token))
                    })
                    .map(str::to_string)
            });

        let model_raw = re(
            r"(?i)\b(?:RTX|GTX|RX|GT|HD|Quadro|FirePro)\s?[A-Z]{0,2}\d{3,4}\s?(?:Ti|XT|X|Super|Pro)?|\b(?:SM|MV|AT)\s?\d{2,4}[A-Z]?|\b(?:OptiPlex|ThinkPad|ThinkCentre|EliteDesk|ProDesk|Latitude|Precision|Pavilion|Inspiron|Vostro|PowerEdge|MacBook|Mac Mini)\s?[A-Z0-9]{2,6}",
        )
        .ok()
        .and_then(|re| re.find(&title).or_else(|| re.find(&combined)).map(|m| clean_ws(m.as_str())));
        let model = model_raw.map(|raw| normalize_model(&raw));

        let part_number = if api_part_number.trim().is_empty() {
            labeled_value(&combined, &["Part Number", "Part No", "P/N", "MPN"])
        } else {
            Some(api_part_number.trim().to_string())
        };

        let mut capacities: Vec<String> = Vec::new();
        if let Ok(re) = re(r"(?i)\b(\d{1,4}(?:\.\d)?)\s?(GB|TB|MB)\b") {
            for caps in re.captures_iter(&combined) {
                let token = format!(
                    "{} {}",
                    caps.get(1).map(|m| m.as_str()).unwrap_or_default(),
                    caps.get(2)
                        .map(|m| m.as_str().to_uppercase())
                        .unwrap_or_default()
                );
                if !capacities.contains(&token) {
                    capacities.push(token);
                }
                if capacities.len() >= 8 {
                    break;
                }
            }
        }

        let mut notes: Vec<Attribute> = Vec::new();
        let description_lower = description.to_lowercase();
        for label in NOTE_LABELS {
            if notes.len() >= 12 {
                break;
            }
            // Most labels never appear; skip the regex work entirely.
            if !description_lower.contains(&label.to_lowercase()) {
                continue;
            }
            if let Some(value) = labeled_value(&description, &[*label])
                && !notes
                    .iter()
                    .any(|note| note.label.eq_ignore_ascii_case(label))
            {
                notes.push(Attribute::new(*label, value));
            }
        }

        // `2GB DDR3` on a graphics card is VRAM, not system memory.
        let resolved_vram = vram_gb.filter(|_| gpu_context || memory_kind.is_some());
        if gpu_context && !explicit_ram && resolved_vram.is_some() && memory_gb == resolved_vram {
            memory_gb = None;
        }

        let mut sheet = Self {
            brand,
            model,
            vram_gb: resolved_vram,
            memory_gb,
            memory_kind,
            storage_gb: storage_pair.as_ref().map(|(size, _)| *size),
            storage_kind: storage_pair.map(|(_, kind)| kind),
            cpu_model,
            os,
            form_factor,
            megapixels,
            optical_zoom,
            resolution,
            connectivity,
            condition,
            part_number,
            capacities,
            notes,
            chips: Vec::new(),
            description_available: !description.trim().is_empty(),
        };
        sheet.chips = sheet.build_chips();
        sheet
    }

    /// Compact, display-ready chips ordered by usefulness.
    pub fn chips(&self) -> Vec<Attribute> {
        self.chips.clone()
    }

    fn build_chips(&self) -> Vec<Attribute> {
        let mut chips = Vec::new();
        if let Some(vram) = self.vram_gb {
            chips.push(Attribute::new("VRAM", format!("{vram} GB")));
        }
        if let Some(memory) = self.memory_gb {
            let kind = self
                .memory_kind
                .as_deref()
                .map(|kind| format!(" {kind}"))
                .unwrap_or_default();
            chips.push(Attribute::new("RAM", format!("{memory} GB{kind}")));
        }
        if let Some(storage) = self.storage_gb {
            chips.push(Attribute::new(
                "Storage",
                format!(
                    "{storage} GB {}",
                    self.storage_kind.clone().unwrap_or_default()
                )
                .trim()
                .to_string(),
            ));
        }
        if let Some(cpu) = &self.cpu_model {
            chips.push(Attribute::new("CPU", cpu.clone()));
        }
        if let Some(mp) = self.megapixels {
            chips.push(Attribute::new("Sensor", format!("{} MP", trim_float(mp))));
        }
        if let Some(zoom) = self.optical_zoom {
            chips.push(Attribute::new("Zoom", format!("{zoom}x")));
        }
        if let Some(resolution) = &self.resolution {
            chips.push(Attribute::new("Res", resolution.clone()));
        }
        if let Some(os) = &self.os {
            chips.push(Attribute::new("OS", os.clone()));
        }
        if let Some(form) = &self.form_factor {
            chips.push(Attribute::new("Form", form.clone()));
        }
        if let Some(condition) = &self.condition {
            chips.push(Attribute::new("Condition", condition.clone()));
        }
        if let Some(brand) = &self.brand {
            chips.push(Attribute::new("Brand", brand.clone()));
        }
        if let Some(model) = &self.model {
            chips.push(Attribute::new("Model", model.clone()));
        }
        for capacity in &self.capacities {
            chips.push(Attribute::new("Size", capacity.clone()));
        }
        if !self.connectivity.is_empty() {
            chips.push(Attribute::new("Ports", self.connectivity.join(" · ")));
        }
        chips.extend(self.notes.iter().cloned());

        let mut seen_capacity = std::collections::BTreeSet::new();
        let mut seen_label = std::collections::BTreeSet::new();
        chips.retain(|chip| {
            let is_capacity = matches!(chip.label.as_str(), "VRAM" | "RAM" | "Storage" | "Size");
            if is_capacity {
                let key = chip.value.to_lowercase().replace(' ', "");
                seen_capacity.insert(key)
            } else {
                seen_label.insert(chip.label.clone())
            }
        });
        chips
    }
}

static SPEC_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, ItemSpecs>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Mining is deterministic for a given text, so memoize by content key. This
/// keeps repeated dashboard loads (HTML refreshes, TUI reloads) cheap.
fn memoized_specs(key: String, build: impl FnOnce() -> ItemSpecs) -> ItemSpecs {
    if let Ok(cache) = SPEC_CACHE.lock()
        && let Some(found) = cache.get(&key)
    {
        return found.clone();
    }
    let specs = build();
    if let Ok(mut cache) = SPEC_CACHE.lock() {
        if cache.len() > 8192 {
            cache.clear();
        }
        cache.insert(key, specs.clone());
    }
    specs
}

static REGEX_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, Regex>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Compile (and memoize) a regex. Spec mining reuses a few dozen patterns across
/// thousands of rows, so compiling once per pattern matters for UI latency.
fn re(pattern: &str) -> Result<Regex, regex::Error> {
    if let Ok(cache) = REGEX_CACHE.lock()
        && let Some(found) = cache.get(pattern)
    {
        return Ok(found.clone());
    }
    let compiled = regex::Regex::new(pattern)?;
    if let Ok(mut cache) = REGEX_CACHE.lock() {
        cache.insert(pattern.to_string(), compiled.clone());
    }
    Ok(compiled)
}

/// Build a case-insensitive regex for a canonical token such as `USB 3.0`,
/// `Wi-Fi`, or `3.5mm`, tolerating optional spaces and hyphens.
fn token_pattern(token: &str) -> String {
    let mut pattern = String::from("(?i)\\b");
    for ch in token.chars() {
        match ch {
            ' ' | '-' | '_' => pattern.push_str("[- ]?"),
            '.' => pattern.push_str("\\."),
            other => pattern.push_str(&regex::escape(&other.to_string())),
        }
    }
    pattern.push_str("\\b");
    pattern
}

fn normalize_model(raw: &str) -> String {
    let mut parts = raw.split_whitespace();
    let Some(first) = parts.next() else {
        return raw.to_string();
    };
    let upper_first = match first.to_lowercase().as_str() {
        "gtx" | "rtx" | "rx" | "hd" | "gt" | "quadro" | "firepro" | "radeon" | "geforce" => {
            first.to_uppercase()
        }
        _ => first.to_string(),
    };
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() {
        upper_first
    } else {
        format!("{} {}", upper_first, rest.join(" "))
    }
}

fn clean_ws(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn trim_float(value: f32) -> String {
    if (value.fract() - 0.0).abs() < 0.001 {
        format!("{}", value as u32)
    } else {
        format!("{value}")
    }
}

fn strip_markup(raw: &str) -> String {
    let without_tags = re(r"(?s)<[^>]*>")
        .ok()
        .map(|re| re.replace_all(raw, " ").to_string())
        .unwrap_or_else(|| raw.to_string());
    without_tags
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Extract `Label: value` pairs, stopping at the next label so runs like
/// `Memory Size: 2 GB Memory Type: GDDR5` yield a single clean value.
fn labeled_value(text: &str, labels: &[&str]) -> Option<String> {
    for label in labels {
        let pattern = format!(
            r"(?i)\b{}[ \t]*[:=][ \t]*([^\n\r;{{}}]{{1,80}})",
            regex::escape(label)
        );
        let Ok(re) = re(&pattern) else {
            continue;
        };
        let Some(caps) = re.captures(text) else {
            continue;
        };
        let Some(value) = caps.get(1) else {
            continue;
        };
        let cleaned = clean_ws(trim_at_boundary(value.as_str()));
        if !cleaned.is_empty() && cleaned.len() <= 60 {
            return Some(cleaned);
        }
    }
    None
}

/// Cut a captured run at the next `Label:` token or at a sentence boundary.
fn trim_at_boundary(raw: &str) -> &str {
    let mut end = raw.len();
    if let Ok(re) = re(
        r"(?i)\b(?:memory size|memory|model|interface|type|size|capacity|color|dimensions|weight|power|voltage|ports?|connectivity|resolution|zoom|sensor|brand|condition|part number|speed|socket|form factor|storage|ram)\b(?:[ \t]+[A-Za-z]+){0,2}[ \t]*[:=]",
    ) && let Some(found) = re.find(raw)
        && found.start() > 0
    {
        end = end.min(found.start());
    }
    let punctuation =
        |c: char| c == '.' || c == ',' || c == '-' || c == ':' || c == '/' || c == '|';
    let slice = raw[..end].trim();
    // Drop trailing sentences: "2 GB. This card is untested."
    if let Some(index) = slice.find(". ") {
        let (head, tail) = slice.split_at(index);
        if !tail.trim_start_matches('.').trim().is_empty() {
            return head.trim_end_matches(punctuation).trim_end();
        }
    }
    slice.trim_end_matches(punctuation).trim_end()
}

fn detect_condition(text: &str) -> Option<String> {
    let checks: &[(&str, &str)] = &[
        (r"(?i)\bfor parts(?: only| or repair)?\b", "For parts"),
        (r"(?i)\buntested\b", "Untested"),
        (
            r"(?i)\bnot (?:working|functional)\b|\bnon-?working\b|\bdoes not work\b|\bdead\b",
            "Not working",
        ),
        (r"(?i)\bas[- ]is\b", "As-is"),
        (
            r"(?i)\b(?:sealed|unopened|brand new|NIB|NOS)\b",
            "New / sealed",
        ),
        (r"(?i)\bopen box\b", "Open box"),
        (
            r"(?i)\btested(?: working| and works)?\b|\bworking\b",
            "Tested working",
        ),
        (r"(?i)\bpre-?owned\b|\bused\b", "Used"),
    ];
    for (pattern, label) in checks {
        if re(pattern).map(|re| re.is_match(text)).unwrap_or(false) {
            return Some((*label).to_string());
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardProfile {
    pub slug: String,
    pub label: String,
    pub search_text: String,
    pub enabled: bool,
    pub relevance_mode: String,
    pub schedule_every_hours: Option<u32>,
    pub last_run_at: Option<DateTime<Utc>>,
    pub latest_run_id: Option<i64>,
    pub latest_run_at: Option<DateTime<Utc>>,
    pub item_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardRow {
    pub slug: String,
    pub run_id: i64,
    pub item_id: i64,
    pub title: String,
    pub item_url: String,
    pub image_url: Option<String>,
    pub current_price: Option<f64>,
    pub minimum_bid: Option<f64>,
    pub buy_now_price: Option<f64>,
    pub num_bids: Option<i64>,
    pub shipping_price: Option<f64>,
    pub category_name: Option<String>,
    pub seller_id: Option<i64>,
    pub end_time: Option<String>,
    pub end_epoch_ms: Option<i64>,
    pub observed_at: DateTime<Utc>,
    pub first_observed_at: Option<DateTime<Utc>>,
    pub previous_price: Option<f64>,
    pub previous_num_bids: Option<i64>,
    /// Whether the item title genuinely contains the tracked keyword. The buyer
    /// API also returns loose substring hits ("AMD" matching "Camden"), so the
    /// UI needs a trustworthy relevance signal.
    pub matches_keyword: bool,
    /// `0` auction, `1` buy-it-now (fixed price), `2` auction with a buy-now option.
    pub listing_type: Option<i64>,
    /// True for fixed-price listings, which carry far-future "end" times.
    pub fixed_price: bool,
    /// Gallery images in display order; at least one entry when known.
    pub image_urls: Vec<String>,
    pub watched: bool,
    pub watch_notes: Option<String>,
    pub ignored: bool,
    pub ignore_reason: Option<String>,
    pub latest_detail_fetched_at: Option<DateTime<Utc>>,
    /// Mined attributes from the title, plus the description when a detail
    /// snapshot exists. Always present; may be title-only.
    pub specs: ItemSpecs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dashboard {
    pub generated_at: DateTime<Utc>,
    pub profiles: Vec<DashboardProfile>,
    pub rows: Vec<DashboardRow>,
    pub watchlist: Vec<WatchlistReviewRow>,
    pub ignored: Vec<IgnoredItemRow>,
}

impl Dashboard {
    pub fn rows_for(&self, slug: &str) -> Vec<&DashboardRow> {
        self.rows.iter().filter(|row| row.slug == slug).collect()
    }

    pub fn distinct_item_count(&self) -> usize {
        let mut ids = BTreeMap::new();
        for row in &self.rows {
            ids.insert(row.item_id, ());
        }
        ids.len()
    }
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
        let specs = ItemSpecs::from_item_detail(detail);
        Self {
            cpu_model: specs.cpu_model,
            ram_gb: specs.memory_gb,
            storage_gb: specs.storage_gb,
            storage_kind: specs.storage_kind,
            os: specs.os,
            form_factor: specs.form_factor,
        }
    }

    #[allow(dead_code)]
    fn from_item_detail_legacy(detail: &ItemDetail) -> Self {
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
            PRAGMA busy_timeout = 5000;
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
                relevance_mode TEXT NOT NULL DEFAULT 'all',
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
                batch TEXT,
                search_text TEXT NOT NULL,
                page INTEGER NOT NULL,
                page_size INTEGER NOT NULL,
                result_count INTEGER NOT NULL,
                started_at TEXT NOT NULL,
                completed_at TEXT NOT NULL,
                FOREIGN KEY (profile_id) REFERENCES tracked_search_profiles(id)
            );
            CREATE TABLE IF NOT EXISTS ignored_items (
                item_id INTEGER PRIMARY KEY,
                reason TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (item_id) REFERENCES items(item_id)
            );
            CREATE TABLE IF NOT EXISTS item_images (
                item_id INTEGER NOT NULL,
                ordinal INTEGER NOT NULL,
                url TEXT NOT NULL,
                PRIMARY KEY (item_id, ordinal),
                FOREIGN KEY (item_id) REFERENCES items(item_id)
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
        let has_relevance_mode = {
            let mut stmt = conn.prepare("PRAGMA table_info(tracked_search_profiles)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut cols = Vec::new();
            for row in rows {
                cols.push(row?);
            }
            cols.contains(&"relevance_mode".to_string())
        };
        if !has_relevance_mode {
            conn.execute(
                "ALTER TABLE tracked_search_profiles ADD COLUMN relevance_mode TEXT NOT NULL DEFAULT 'all'",
                [],
            )?;
        }
        let has_run_batch = {
            let mut stmt = conn.prepare("PRAGMA table_info(search_runs)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut cols = Vec::new();
            for row in rows {
                cols.push(row?);
            }
            cols.contains(&"batch".to_string())
        };
        if !has_run_batch {
            conn.execute("ALTER TABLE search_runs ADD COLUMN batch TEXT", [])?;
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
                enabled, relevance_mode, schedule_every_hours, last_run_at, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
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
                profile.relevance_mode,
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
                   closed_days_back, enabled, relevance_mode, schedule_every_hours,
                   last_run_at, created_at, updated_at
            FROM tracked_search_profiles
            ORDER BY slug ASC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            let last_run_at: Option<String> = row.get(15)?;
            let created_at: String = row.get(16)?;
            let updated_at: String = row.get(17)?;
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
                relevance_mode: row.get(13)?,
                schedule_every_hours: row.get::<_, Option<i64>>(14)?.map(|v| v as u32),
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

    /// Update a profile's sort column/direction. Returns whether the slug existed.
    pub fn set_profile_sort(
        &mut self,
        slug: &str,
        sort_column: &str,
        descending: bool,
    ) -> anyhow::Result<bool> {
        let changed = self.conn.execute(
            r#"
            UPDATE tracked_search_profiles
            SET sort_column = ?2, sort_descending = ?3, updated_at = ?4
            WHERE slug = ?1
            "#,
            params![
                slug,
                sort_column,
                i64::from(descending),
                Utc::now().to_rfc3339()
            ],
        )?;
        Ok(changed > 0)
    }

    /// Restrict (or widen) a profile to a category subtree.
    pub fn set_profile_category(
        &mut self,
        slug: &str,
        category_id: i64,
        cat_ids: &str,
    ) -> anyhow::Result<bool> {
        let changed = self.conn.execute(
            r#"
            UPDATE tracked_search_profiles
            SET category_id = ?2, cat_ids = ?3, updated_at = ?4
            WHERE slug = ?1
            "#,
            params![slug, category_id, cat_ids, Utc::now().to_rfc3339()],
        )?;
        Ok(changed > 0)
    }

    /// Update a profile's relevance mode (`all` or `any`). Returns whether it existed.
    pub fn set_profile_relevance(&mut self, slug: &str, mode: &str) -> anyhow::Result<bool> {
        let mode = mode.to_lowercase();
        if mode != "all" && mode != "any" {
            anyhow::bail!("relevance mode must be `all` or `any`");
        }
        let changed = self.conn.execute(
            r#"
            UPDATE tracked_search_profiles
            SET relevance_mode = ?2, updated_at = ?3
            WHERE slug = ?1
            "#,
            params![slug, mode, Utc::now().to_rfc3339()],
        )?;
        Ok(changed > 0)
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
        let batch = format!("ad-hoc-{}", observed_at.timestamp_micros());
        self.sync_search_items_internal(
            None,
            Some(&batch),
            search_text,
            page,
            page_size,
            observed_at,
            items,
        )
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
        let batch = format!("single-{}-{page}", observed_at.timestamp_micros());
        self.sync_search_items_for_profile_batch(
            profile_id,
            Some(&batch),
            search_text,
            page,
            page_size,
            observed_at,
            items,
        )
    }

    /// Record one page of a profile sync under an explicit batch id.
    ///
    /// Every page of one `track-sync --pages N` shares a batch id so the pages
    /// read as a single collection pass; a later sync gets a new id and
    /// therefore a new batch, even when it runs seconds after the previous one.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_search_items_for_profile_batch(
        &mut self,
        profile_id: i64,
        batch: Option<&str>,
        search_text: &str,
        page: u32,
        page_size: u32,
        observed_at: DateTime<Utc>,
        items: &[SearchItem],
    ) -> anyhow::Result<SyncSummary> {
        let fallback = format!("single-{}-{page}", observed_at.timestamp_micros());
        let batch = batch.unwrap_or(&fallback);
        self.sync_search_items_internal(
            Some(profile_id),
            Some(batch),
            search_text,
            page,
            page_size,
            observed_at,
            items,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn sync_search_items_internal(
        &mut self,
        profile_id: Option<i64>,
        batch: Option<&str>,
        search_text: &str,
        page: u32,
        page_size: u32,
        observed_at: DateTime<Utc>,
        items: &[SearchItem],
    ) -> anyhow::Result<SyncSummary> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO search_runs (profile_id, batch, search_text, page, page_size, result_count, started_at, completed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                profile_id,
                batch,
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

            // Search only knows the primary image; keep richer detail galleries intact.
            if let Some(url) = item.image_url.as_deref().map(normalize_image_url) {
                tx.execute(
                    r#"
                    INSERT INTO item_images (item_id, ordinal, url)
                    SELECT ?1, 0, ?2
                    WHERE NOT EXISTS (SELECT 1 FROM item_images WHERE item_id = ?1)
                    "#,
                    params![item.item_id, url],
                )?;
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
        let gallery = detail.image_urls();
        if !gallery.is_empty() {
            tx.execute(
                "DELETE FROM item_images WHERE item_id = ?1",
                params![detail.item_id],
            )?;
            for (ordinal, url) in gallery.iter().enumerate() {
                tx.execute(
                    "INSERT OR REPLACE INTO item_images (item_id, ordinal, url) VALUES (?1, ?2, ?3)",
                    params![detail.item_id, ordinal as i64, url],
                )?;
            }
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
        // Watch and ignore are mutually exclusive intents.
        self.conn.execute(
            "DELETE FROM ignored_items WHERE item_id = ?1",
            params![item_id],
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

    pub fn upsert_ignored_item(
        &mut self,
        item_id: i64,
        reason: Option<&str>,
        now: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        self.conn.execute(
            r#"
            INSERT INTO ignored_items (item_id, reason, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(item_id) DO UPDATE SET
                reason=excluded.reason,
                updated_at=excluded.updated_at
            "#,
            params![item_id, reason, now.to_rfc3339(), now.to_rfc3339()],
        )?;
        // Ignoring an item supersedes watching it.
        self.conn.execute(
            "DELETE FROM watchlist_entries WHERE item_id = ?1",
            params![item_id],
        )?;
        Ok(())
    }

    pub fn remove_ignored_item(&mut self, item_id: i64) -> anyhow::Result<bool> {
        let changed = self.conn.execute(
            "DELETE FROM ignored_items WHERE item_id = ?1",
            params![item_id],
        )?;
        Ok(changed > 0)
    }

    pub fn ignored_item_ids(&self) -> anyhow::Result<Vec<i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT item_id FROM ignored_items ORDER BY updated_at DESC, item_id DESC")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn ignored_items(&self) -> anyhow::Result<Vec<IgnoredItemRow>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT ig.item_id, i.title, i.image_url, i.current_price, i.num_bids, i.end_time,
                   ig.reason, ig.created_at
            FROM ignored_items ig
            LEFT JOIN items i ON i.item_id = ig.item_id
            ORDER BY ig.updated_at DESC, ig.item_id DESC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            let created_at: String = row.get(7)?;
            let end_time: Option<String> = row.get(5)?;
            let item_id: i64 = row.get(0)?;
            Ok(IgnoredItemRow {
                item_id,
                title: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                image_url: row
                    .get::<_, Option<String>>(2)?
                    .map(|raw| normalize_image_url(&raw)),
                current_price: row.get(3)?,
                num_bids: row.get(4)?,
                end_epoch_ms: end_time.as_deref().and_then(end_epoch_ms),
                end_time,
                reason: row.get(6)?,
                created_at: parse_rfc3339_utc(&created_at).unwrap_or_else(Utc::now),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn detail_fetched_at(&self, item_id: i64) -> anyhow::Result<Option<DateTime<Utc>>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                r#"
                SELECT MAX(fetched_at)
                FROM item_detail_snapshots
                WHERE item_id = ?1
                "#,
                params![item_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(raw.as_deref().and_then(parse_rfc3339_utc))
    }

    /// Item ids from a profile's latest sync batch, ordered by auction end time.
    pub fn latest_profile_item_ids(&self, slug: &str, limit: u32) -> anyhow::Result<Vec<i64>> {
        let profile_id: i64 = match self
            .conn
            .query_row(
                "SELECT id FROM tracked_search_profiles WHERE slug = ?1",
                params![slug],
                |row| row.get(0),
            )
            .optional()?
        {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };
        let batch = self.latest_batch(profile_id)?;
        if batch.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = Self::run_id_placeholders(batch.len());
        let sql = format!(
            r#"
            SELECT o.item_id
            FROM observations o
            WHERE o.id IN (
                SELECT MAX(o2.id) FROM observations o2
                WHERE o2.run_id IN ({placeholders})
                GROUP BY o2.item_id
            )
            ORDER BY o.end_time IS NULL, o.end_time ASC, o.item_id ASC
            LIMIT ?
            "#
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let limit_box = i64::from(limit);
        let mut ordered: Vec<&dyn rusqlite::ToSql> = Vec::new();
        for value in &batch {
            ordered.push(value);
        }
        ordered.push(&limit_box);
        let rows = stmt.query_map(&ordered[..], |row| row.get(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Full drilldown for one item: current state, newest detail snapshot, mined
    /// specs, gallery, bid history and diffs, watch/ignore state, and the tracked
    /// profiles that surfaced it.
    pub fn item_review_detail(&self, item_id: i64) -> anyhow::Result<Option<ItemReviewDetail>> {
        #[derive(Debug)]
        struct ItemState {
            title: String,
            category_name: Option<String>,
            current_price: Option<f64>,
            minimum_bid: Option<f64>,
            buy_now_price: Option<f64>,
            num_bids: Option<i64>,
            shipping_price: Option<f64>,
            seller_id: Option<i64>,
            listing_type: Option<i64>,
            end_time: Option<String>,
            image_url: Option<String>,
        }

        let item: Option<ItemState> = self
            .conn
            .query_row(
                r#"
                SELECT title, category_name, current_price, minimum_bid, buy_now_price,
                       num_bids, shipping_price, seller_id, listing_type, end_time, image_url
                FROM items
                WHERE item_id = ?1
                "#,
                params![item_id],
                |row| {
                    Ok(ItemState {
                        title: row.get(0)?,
                        category_name: row.get(1)?,
                        current_price: row.get(2)?,
                        minimum_bid: row.get(3)?,
                        buy_now_price: row.get(4)?,
                        num_bids: row.get(5)?,
                        shipping_price: row.get(6)?,
                        seller_id: row.get(7)?,
                        listing_type: row.get(8)?,
                        end_time: row.get(9)?,
                        image_url: row.get(10)?,
                    })
                },
            )
            .optional()?;
        let Some(item) = item else {
            return Ok(None);
        };
        let ItemState {
            title,
            category_name,
            current_price,
            minimum_bid,
            buy_now_price,
            num_bids,
            shipping_price,
            seller_id,
            listing_type,
            end_time,
            image_url: primary_image,
        } = item;

        let snapshot: Option<(String, Option<String>, Option<String>)> = self
            .conn
            .query_row(
                r#"
                SELECT fetched_at, description, seller_company_name
                FROM item_detail_snapshots
                WHERE item_id = ?1
                ORDER BY fetched_at DESC, id DESC
                LIMIT 1
                "#,
                params![item_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        let mut image_urls: Vec<String> = {
            let mut stmt = self.conn.prepare(
                "SELECT url FROM item_images WHERE item_id = ?1 ORDER BY ordinal LIMIT 12",
            )?;
            let rows = stmt.query_map(params![item_id], |row| row.get::<_, String>(0))?;
            let mut urls = Vec::new();
            for row in rows {
                urls.push(row?);
            }
            urls
        };
        if image_urls.is_empty()
            && let Some(primary) = primary_image
        {
            image_urls.push(normalize_image_url(&primary));
        }

        let mut profiles: Vec<String> = {
            let mut stmt = self.conn.prepare(
                r#"
                SELECT DISTINCT p.slug
                FROM observations o
                JOIN search_runs sr ON sr.id = o.run_id
                JOIN tracked_search_profiles p ON p.id = sr.profile_id
                WHERE o.item_id = ?1
                ORDER BY p.slug
                "#,
            )?;
            let rows = stmt.query_map(params![item_id], |row| row.get::<_, String>(0))?;
            let mut slugs = Vec::new();
            for row in rows {
                slugs.push(row?);
            }
            slugs
        };
        profiles.sort();

        let watch_notes: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT notes FROM watchlist_entries WHERE item_id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .optional()?;
        let ignore_reason: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT reason FROM ignored_items WHERE item_id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .optional()?;

        let specs = self.latest_item_specs(item_id)?.unwrap_or_else(|| {
            memoized_specs(format!("title|{title}"), || {
                ItemSpecs::mine(&title, "", "", "")
            })
        });

        Ok(Some(ItemReviewDetail {
            item_id,
            title,
            item_url: item_url(item_id),
            category_name,
            current_price,
            minimum_bid,
            buy_now_price,
            num_bids,
            shipping_price,
            seller_id,
            seller_company_name: snapshot.as_ref().and_then(|(_, _, seller)| seller.clone()),
            listing_type,
            fixed_price: listing_type == Some(1),
            end_epoch_ms: end_time.as_deref().and_then(end_epoch_ms),
            end_time,
            image_urls,
            description: snapshot
                .as_ref()
                .and_then(|(_, description, _)| description.clone()),
            latest_detail_fetched_at: snapshot
                .as_ref()
                .and_then(|(fetched_at, _, _)| parse_rfc3339_utc(fetched_at)),
            specs,
            bid_history: self.latest_bid_history(item_id, 25)?,
            bid_history_diff: self.latest_bid_history_diff(item_id)?,
            watched: watch_notes.is_some(),
            watch_notes: watch_notes.flatten(),
            ignored: ignore_reason.is_some(),
            ignore_reason: ignore_reason.flatten(),
            profiles,
        }))
    }

    /// Mined attributes from the newest detail snapshot for an item.
    pub fn latest_item_specs(&self, item_id: i64) -> anyhow::Result<Option<ItemSpecs>> {
        let row: Option<(String, Option<String>, String)> = self
            .conn
            .query_row(
                r#"
                SELECT title, description, raw_json
                FROM item_detail_snapshots
                WHERE item_id = ?1
                ORDER BY fetched_at DESC, id DESC
                LIMIT 1
                "#,
                params![item_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((title, description, raw)) = row else {
            return Ok(None);
        };
        let value: Value = serde_json::from_str(&raw)?;
        let keywords = value.get("keyWords").and_then(Value::as_str).unwrap_or("");
        let part_number = value
            .get("itemPartNumber")
            .and_then(Value::as_str)
            .unwrap_or("");
        let description = description.unwrap_or_default();
        let key = format!(
            "detail|{}|{}|{}|{}|{}",
            item_id, title, description, keywords, part_number
        );
        Ok(Some(memoized_specs(key, || {
            ItemSpecs::mine(&title, &description, keywords, part_number)
        })))
    }

    pub fn item_exists(&self, item_id: i64) -> anyhow::Result<bool> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT item_id FROM items WHERE item_id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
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

    pub fn dashboard(&self, per_keyword_limit: u32) -> anyhow::Result<Dashboard> {
        let mut profiles = Vec::new();
        let mut rows = Vec::new();
        for profile in self.list_tracked_profiles()? {
            let latest_run: Option<(i64, String)> = self
                .conn
                .query_row(
                    r#"
                    SELECT id, completed_at
                    FROM search_runs
                    WHERE profile_id = ?1
                    ORDER BY completed_at DESC, id DESC
                    LIMIT 1
                    "#,
                    params![profile.id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;

            let keyword = keyword_matcher(&profile.search_text, &profile.relevance_mode);
            let batch = self.run_batches(profile.id)?;
            let latest_batch = batch.first().cloned().unwrap_or_default();
            let profile_rows = self.dashboard_rows(
                &profile.slug,
                profile.id,
                &latest_batch,
                per_keyword_limit,
                keyword.as_ref(),
            )?;

            profiles.push(DashboardProfile {
                slug: profile.slug.clone(),
                label: profile.label.clone(),
                search_text: profile.search_text.clone(),
                enabled: profile.enabled,
                relevance_mode: profile.relevance_mode.clone(),
                schedule_every_hours: profile.schedule_every_hours,
                last_run_at: profile.last_run_at,
                latest_run_id: latest_run.as_ref().map(|(id, _)| *id),
                latest_run_at: latest_run
                    .as_ref()
                    .map(|(_, at)| at.as_str())
                    .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
                    .map(|at| at.with_timezone(&Utc)),
                item_count: profile_rows.len(),
            });
            rows.extend(profile_rows);
        }

        Ok(Dashboard {
            generated_at: Utc::now(),
            profiles,
            rows,
            watchlist: self.watchlist_review()?,
            ignored: self.ignored_items()?,
        })
    }

    fn dashboard_rows(
        &self,
        slug: &str,
        profile_id: i64,
        run_ids: &[i64],
        limit: u32,
        keyword: Option<&(Vec<Regex>, bool)>,
    ) -> anyhow::Result<Vec<DashboardRow>> {
        if run_ids.is_empty() {
            return Ok(Vec::new());
        }
        let min_run = run_ids.iter().copied().min().unwrap_or(0);
        let placeholders = Self::run_id_placeholders(run_ids.len());
        // ?1 = profile id, ?2 = batch floor, ?3.. = run ids, then limit.
        let sql = format!(
            r#"
            SELECT
                o.run_id,
                o.item_id,
                i.title,
                i.image_url,
                o.current_price,
                i.minimum_bid,
                i.buy_now_price,
                o.num_bids,
                i.shipping_price,
                i.category_name,
                i.seller_id,
                o.end_time,
                o.observed_at,
                (
                    SELECT MIN(prior_o.observed_at)
                    FROM observations prior_o
                    JOIN search_runs prior_sr ON prior_sr.id = prior_o.run_id
                    WHERE prior_sr.profile_id = ? AND prior_o.item_id = o.item_id
                ) AS first_observed_at,
                prev.current_price AS previous_price,
                prev.num_bids AS previous_num_bids,
                w.notes AS watch_notes,
                CASE WHEN w.item_id IS NULL THEN 0 ELSE 1 END AS watched,
                (
                    SELECT MAX(d.fetched_at)
                    FROM item_detail_snapshots d
                    WHERE d.item_id = o.item_id
                ) AS latest_detail_at,
                ig.reason AS ignore_reason,
                CASE WHEN ig.item_id IS NULL THEN 0 ELSE 1 END AS ignored,
                i.listing_type,
                (
                    SELECT GROUP_CONCAT(url, char(31))
                    FROM (
                        SELECT url FROM item_images
                        WHERE item_id = o.item_id
                        ORDER BY ordinal
                        LIMIT 12
                    )
                ) AS image_list
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            LEFT JOIN watchlist_entries w ON w.item_id = o.item_id
            LEFT JOIN ignored_items ig ON ig.item_id = o.item_id
            LEFT JOIN observations prev ON prev.id = (
                SELECT prior_o2.id
                FROM observations prior_o2
                JOIN search_runs prior_sr2 ON prior_sr2.id = prior_o2.run_id
                WHERE prior_sr2.profile_id = ?
                  AND prior_o2.item_id = o.item_id
                  AND prior_sr2.id < ?
                ORDER BY prior_o2.observed_at DESC, prior_o2.id DESC
                LIMIT 1
            )
            WHERE o.id IN (
                SELECT MAX(o2.id) FROM observations o2
                WHERE o2.run_id IN ({placeholders})
                GROUP BY o2.item_id
            )
            ORDER BY o.end_time IS NULL, o.end_time ASC, o.item_id ASC
            LIMIT ?
            "#,
            placeholders = placeholders
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut out = Vec::new();
        let run_values: Vec<i64> = run_ids.to_vec();
        let limit_box = i64::from(limit);
        // Textual order: first-seen profile, prev-join profile + floor, IN list, limit.
        let mut ordered: Vec<&dyn rusqlite::ToSql> = vec![&profile_id, &profile_id, &min_run];
        for value in &run_values {
            ordered.push(value);
        }
        ordered.push(&limit_box);
        let cols = stmt.query_map(&ordered[..], |row| {
            let item_id: i64 = row.get(1)?;
            let end_time: Option<String> = row.get(11)?;
            let observed_at: String = row.get(12)?;
            let first_observed_at: Option<String> = row.get(13)?;
            let latest_detail_at: Option<String> = row.get(18)?;
            let watch_notes: Option<String> = row.get(16)?;
            let watched: i64 = row.get(17)?;
            let ignore_reason: Option<String> = row.get(19)?;
            let ignored: i64 = row.get(20)?;
            let listing_type: Option<i64> = row.get(21)?;
            let image_list: Option<String> = row.get(22)?;
            let primary_image = row
                .get::<_, Option<String>>(3)?
                .map(|raw| normalize_image_url(&raw));
            let image_urls: Vec<String> = match image_list {
                Some(list) if !list.is_empty() => list
                    .split(char::from(31))
                    .map(str::to_string)
                    .collect::<Vec<String>>(),
                _ => primary_image.iter().cloned().collect(),
            };
            Ok(DashboardRow {
                slug: String::new(),
                run_id: row.get(0)?,
                item_id,
                title: row.get(2)?,
                item_url: item_url(item_id),
                image_url: image_urls.first().cloned(),
                current_price: row.get(4)?,
                minimum_bid: row.get(5)?,
                buy_now_price: row.get(6)?,
                num_bids: row.get(7)?,
                shipping_price: row.get(8)?,
                category_name: row.get(9)?,
                seller_id: row.get(10)?,
                end_time: end_time.clone(),
                end_epoch_ms: end_time.as_deref().and_then(end_epoch_ms),
                observed_at: parse_rfc3339_utc(&observed_at).unwrap_or_else(Utc::now),
                first_observed_at: first_observed_at.as_deref().and_then(parse_rfc3339_utc),
                previous_price: row.get(14)?,
                previous_num_bids: row.get(15)?,
                matches_keyword: true,
                listing_type,
                fixed_price: listing_type == Some(1),
                image_urls,
                watched: watched != 0,
                watch_notes,
                ignored: ignored != 0,
                ignore_reason,
                latest_detail_fetched_at: latest_detail_at.as_deref().and_then(parse_rfc3339_utc),
                specs: ItemSpecs::default(),
            })
        })?;

        for row in cols {
            let mut row = row?;
            row.slug = slug.to_string();
            row.matches_keyword = keyword
                .map(|(patterns, any)| {
                    let any = *any;
                    if any {
                        patterns.iter().any(|pattern| pattern.is_match(&row.title))
                    } else {
                        patterns.iter().all(|pattern| pattern.is_match(&row.title))
                    }
                })
                .unwrap_or(true);
            row.specs = match self.latest_item_specs(row.item_id)? {
                Some(specs) => specs,
                None => memoized_specs(format!("title|{}", row.title), || {
                    ItemSpecs::mine(&row.title, "", "", "")
                }),
            };
            out.push(row);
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

    /// Group a profile's runs into sync batches, newest batch first.
    ///
    /// `track-sync --pages N` writes one run per page within seconds of each
    /// other, so runs closer together than the batch window belong to the same
    /// collection pass and must be read as a unit.
    /// Group a profile's runs into sync batches, newest batch first.
    ///
    /// `track-sync --pages N` stamps every page with one batch id, so one
    /// collection pass reads as a unit while a later sync — even seconds later,
    /// after a category change — stays its own batch. Runs recorded before
    /// batch ids existed fall back to a time window.
    fn run_batches(&self, profile_id: i64) -> anyhow::Result<Vec<Vec<i64>>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, batch, completed_at
            FROM search_runs
            WHERE profile_id = ?1
            ORDER BY completed_at ASC, id ASC
            "#,
        )?;
        let rows = stmt.query_map(params![profile_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut batches: Vec<Vec<i64>> = Vec::new();
        let mut current_batch: Option<String> = None;
        let mut previous_at: Option<DateTime<Utc>> = None;

        for row in rows {
            let (id, batch, completed_at) = row?;
            let completed_at = parse_rfc3339_utc(&completed_at);
            let same_batch = match (&batch, &current_batch) {
                (Some(current), Some(open)) => current == open,
                _ => false,
            };
            let same_window = current_batch.is_none()
                && batch.is_none()
                && matches!(
                    (previous_at, completed_at),
                    (Some(previous), Some(current))
                        if (current - previous).num_seconds().abs() <= SYNC_BATCH_WINDOW_SECS
                );

            if (same_batch || same_window) && !batches.is_empty() {
                if let Some(group) = batches.last_mut() {
                    group.push(id);
                }
            } else {
                batches.push(vec![id]);
                current_batch = batch.clone();
            }
            previous_at = completed_at;
        }

        Ok(batches.into_iter().rev().collect())
    }

    /// Latest batch of runs for a profile, newest first (empty when never run).
    fn latest_batch(&self, profile_id: i64) -> anyhow::Result<Vec<i64>> {
        Ok(self
            .run_batches(profile_id)?
            .into_iter()
            .next()
            .unwrap_or_default())
    }

    pub fn latest_profile_items(
        &self,
        slug: &str,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileItemRow>> {
        let (profile_id, _) = self.conn.query_row(
            "SELECT id, slug FROM tracked_search_profiles WHERE slug = ?1",
            params![slug],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )?;
        let batch = self.latest_batch(profile_id)?;
        self.profile_items_for_runs_with_first_seen(&batch, profile_id, keyword, limit)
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
            let watch_entry: Option<Option<String>> = self
                .conn
                .query_row(
                    "SELECT notes FROM watchlist_entries WHERE item_id = ?1",
                    params![row.item_id],
                    |db_row| db_row.get(0),
                )
                .optional()?;
            let watched = watch_entry.is_some();
            let watch_notes = watch_entry.flatten();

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
                .map(|(_, detail)| ItemSpecs::from_item_detail(detail));
            let ignore_reason: Option<String> = self
                .conn
                .query_row(
                    "SELECT reason FROM ignored_items WHERE item_id = ?1",
                    params![row.item_id],
                    |db_row| db_row.get(0),
                )
                .optional()?
                .flatten();

            out.push(ProfileReviewRow {
                run_id: row.run_id,
                item_id: row.item_id,
                title: row.title.clone(),
                current_price: row.current_price,
                num_bids: row.num_bids,
                end_time: row.end_time,
                first_seen_in_profile: row.first_seen_in_profile,
                watched,
                watch_notes,
                ignored: ignore_reason.is_some(),
                ignore_reason,
                latest_detail_fetched_at,
                specs: specs.unwrap_or_else(|| ItemSpecs::mine(&row.title, "", "", "")),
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
        let profile_id: i64 = match self
            .conn
            .query_row(
                "SELECT id FROM tracked_search_profiles WHERE slug = ?1",
                params![slug],
                |row| row.get(0),
            )
            .optional()?
        {
            Some(id) => id,
            None => return Ok(None),
        };

        let batches = self.run_batches(profile_id)?;
        let latest_batch = match batches.first() {
            Some(batch) if !batch.is_empty() => batch.clone(),
            _ => return Ok(None),
        };
        let previous_batch = match batches.get(1) {
            Some(batch) if !batch.is_empty() => batch.clone(),
            _ => return Ok(None),
        };
        let latest_run_id = latest_batch.iter().copied().max().unwrap_or(0);
        let previous_run_id = previous_batch.iter().copied().max().unwrap_or(0);

        let latest_rows = self.profile_items_for_runs(&latest_batch, keyword, limit)?;
        let previous_rows = self.profile_items_for_runs(&previous_batch, keyword, limit)?;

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

    fn run_id_placeholders(count: usize) -> String {
        std::iter::repeat_n("?", count)
            .collect::<Vec<_>>()
            .join(",")
    }

    fn profile_items_for_runs_with_first_seen(
        &self,
        run_ids: &[i64],
        profile_id: i64,
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileItemRow>> {
        if run_ids.is_empty() {
            return Ok(Vec::new());
        }
        let min_run = run_ids.iter().copied().min().unwrap_or(0);
        let placeholders = Self::run_id_placeholders(run_ids.len());
        let needle = keyword.map(|k| format!("%{}%", k.to_lowercase()));
        let filter = if needle.is_some() {
            "AND (LOWER(i.title) LIKE ? OR LOWER(o.raw_json) LIKE ?)"
        } else {
            ""
        };
        let sql = format!(
            r#"
            SELECT o.run_id, o.item_id, i.title, o.current_price, o.num_bids, o.end_time,
                   NOT EXISTS (
                       SELECT 1
                       FROM observations prior_o
                       JOIN search_runs prior_sr ON prior_sr.id = prior_o.run_id
                       WHERE prior_sr.profile_id = ?
                         AND prior_o.item_id = o.item_id
                         AND prior_sr.id < ?
                   ) as first_seen_in_profile
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            WHERE o.id IN (
                SELECT MAX(o2.id) FROM observations o2
                WHERE o2.run_id IN ({placeholders})
                GROUP BY o2.item_id
            )
            {filter}
            ORDER BY o.num_bids DESC, o.current_price DESC, o.item_id DESC
            LIMIT ?
            "#
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let map_row = |row: &rusqlite::Row<'_>| {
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

        // Bind in textual order: profile id, batch floor, IN list, filters, limit.
        let profile = profile_id;
        let min_run_box = min_run;
        let limit_box = i64::from(limit);
        let run_values: Vec<i64> = run_ids.to_vec();
        let mut ordered: Vec<&dyn rusqlite::ToSql> = Vec::new();
        ordered.push(&profile);
        ordered.push(&min_run_box);
        for value in &run_values {
            ordered.push(value);
        }
        if let Some(needle) = needle.as_ref() {
            ordered.push(needle);
            ordered.push(needle);
        }
        ordered.push(&limit_box);

        let rows = stmt.query_map(&ordered[..], map_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    fn profile_items_for_runs(
        &self,
        run_ids: &[i64],
        keyword: Option<&str>,
        limit: u32,
    ) -> anyhow::Result<Vec<ProfileItemRow>> {
        if run_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = Self::run_id_placeholders(run_ids.len());
        let needle = keyword.map(|k| format!("%{}%", k.to_lowercase()));
        let filter = if needle.is_some() {
            "AND (LOWER(i.title) LIKE ? OR LOWER(o.raw_json) LIKE ?)"
        } else {
            ""
        };
        let sql = format!(
            r#"
            SELECT o.run_id, o.item_id, i.title, o.current_price, o.num_bids, o.end_time, 0
            FROM observations o
            JOIN items i ON i.item_id = o.item_id
            WHERE o.id IN (
                SELECT MAX(o2.id) FROM observations o2
                WHERE o2.run_id IN ({placeholders})
                GROUP BY o2.item_id
            )
            {filter}
            ORDER BY o.num_bids DESC, o.current_price DESC, o.item_id DESC
            LIMIT ?
            "#
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let run_values: Vec<i64> = run_ids.to_vec();
        let limit_box = i64::from(limit);
        let mut ordered: Vec<&dyn rusqlite::ToSql> = Vec::new();
        for value in &run_values {
            ordered.push(value);
        }
        if let Some(needle) = needle.as_ref() {
            ordered.push(needle);
            ordered.push(needle);
        }
        ordered.push(&limit_box);

        let rows = stmt.query_map(&ordered[..], |row| {
            Ok(ProfileItemRow {
                run_id: row.get(0)?,
                item_id: row.get(1)?,
                title: row.get(2)?,
                current_price: row.get(3)?,
                num_bids: row.get(4)?,
                end_time: row.get(5)?,
                first_seen_in_profile: false,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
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

/// Build a relevance matcher for a tracked search text.
///
/// Single-word terms match on a word prefix (`Microphone` matches
/// `Microphones`). Multi-word terms such as `mac mini` require every token to
/// appear somewhere in the title, which avoids `ring` matching jewellery while
/// still catching `Ring` cameras that add extra words.
fn keyword_matcher(needle: &str, mode: &str) -> Option<(Vec<Regex>, bool)> {
    let tokens: Vec<String> = needle
        .split_whitespace()
        .map(|token| {
            token
                .trim_matches(|c: char| c == '"' || c == ',')
                .to_string()
        })
        .filter(|token| token.len() > 1)
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let patterns: Vec<Regex> = tokens
        .iter()
        .filter_map(|token| re(&format!(r"(?i)\b{}", regex::escape(token))).ok())
        .collect();
    if patterns.is_empty() {
        None
    } else {
        Some((patterns, mode.eq_ignore_ascii_case("any")))
    }
}

pub fn keyword_matches(needle: &str, title: &str) -> bool {
    keyword_matches_with_mode(needle, title, "all")
}

pub fn keyword_matches_with_mode(needle: &str, title: &str, mode: &str) -> bool {
    match keyword_matcher(needle, mode) {
        Some((patterns, any)) => {
            if any {
                patterns.iter().any(|pattern| pattern.is_match(title))
            } else {
                patterns.iter().all(|pattern| pattern.is_match(title))
            }
        }
        None => true,
    }
}

pub fn item_url(item_id: i64) -> String {
    format!("https://shopgoodwill.com/item/{item_id}")
}

pub fn normalize_image_url(raw: &str) -> String {
    raw.replace('\\', "/")
}

fn parse_rfc3339_utc(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn nth_weekday(year: i32, month: u32, weekday: Weekday, n: u32) -> Option<NaiveDate> {
    let mut date = NaiveDate::from_ymd_opt(year, month, 1)?;
    let mut seen = 0;
    loop {
        if date.weekday() == weekday {
            seen += 1;
            if seen == n {
                return Some(date);
            }
        }
        let next = date.succ_opt()?;
        if next.month() != month {
            return None;
        }
        date = next;
    }
}

fn pacific_offset_for_local(local: NaiveDateTime) -> FixedOffset {
    let year = local.year();
    let dst_start = nth_weekday(year, 3, Weekday::Sun, 2).and_then(|d| d.and_hms_opt(2, 0, 0));
    let dst_end = nth_weekday(year, 11, Weekday::Sun, 1).and_then(|d| d.and_hms_opt(2, 0, 0));
    let in_dst = match (dst_start, dst_end) {
        (Some(start), Some(end)) => local >= start && local < end,
        _ => false,
    };
    FixedOffset::west_opt(if in_dst { 7 * 3600 } else { 8 * 3600 })
        .unwrap_or_else(|| FixedOffset::west_opt(8 * 3600).expect("fixed offset is valid"))
}

pub fn parse_sgw_end_time(raw: &str) -> Option<DateTime<Utc>> {
    let trimmed = raw.trim();
    if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S%.f") {
        let offset = pacific_offset_for_local(naive);
        return offset
            .from_local_datetime(&naive)
            .single()
            .map(|dt| dt.with_timezone(&Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%SZ") {
        return Some(Utc.from_utc_datetime(&naive));
    }
    parse_rfc3339_utc(trimmed)
}

pub fn end_epoch_ms(raw: &str) -> Option<i64> {
    parse_sgw_end_time(raw).map(|end| end.timestamp_millis())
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
            relevance_mode: "all".to_string(),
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
        assert!(thinkpad.specs.description_available);
        assert_eq!(
            thinkpad.specs.cpu_model.as_deref(),
            Some("Intel Core i5-10500T")
        );
        assert_eq!(thinkpad.specs.memory_gb, Some(16));
        assert_eq!(thinkpad.specs.storage_gb, Some(512));
        assert_eq!(thinkpad.specs.storage_kind.as_deref(), Some("SSD"));
        assert_eq!(thinkpad.specs.os.as_deref(), Some("Windows 11 Pro"));
        assert_eq!(thinkpad.specs.form_factor.as_deref(), Some("Micro Desktop"));

        let optiplex = rows.iter().find(|row| row.item_id == 271978024).unwrap();
        assert!(!optiplex.watched);
        assert_eq!(optiplex.watch_notes, None);
        assert_eq!(optiplex.specs.cpu_model, None);
        assert!(!optiplex.specs.description_available);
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
    fn detail_image_urls_are_composed_from_server_and_relative_paths() {
        let value = serde_json::json!({
            "itemId": 1,
            "title": "Test GPU",
            "imageServer": "https://shopgoodwillimages.azureedge.net/production/",
            "imageUrlString": "19\\Items\\2026-11-16\\first.jpeg;19\\Items\\2026-11-16\\second.jpeg",
            "image_url_string": null
        });
        let detail = ItemDetail::from_value(value.clone()).unwrap();
        assert_eq!(
            detail.image_url_string.as_deref(),
            Some(
                "https://shopgoodwillimages.azureedge.net/production/19/Items/2026-11-16/first.jpeg"
            )
        );

        // A missing server still yields a host-relative path, never a bare list.
        let mut without_server = value;
        without_server["imageServer"] = serde_json::Value::Null;
        let detail = ItemDetail::from_value(without_server).unwrap();
        assert_eq!(
            detail.image_url_string.as_deref(),
            Some(
                "https://shopgoodwillimages.azureedge.net/production/19/Items/2026-11-16/first.jpeg"
            )
        );

        // Already absolute URLs are preserved.
        let absolute = serde_json::json!({
            "itemId": 2,
            "title": "Absolute",
            "imageServer": "https://example.test/",
            "imageUrlString": "https://cdn.example.test/a.jpeg"
        });
        assert_eq!(
            ItemDetail::from_value(absolute)
                .unwrap()
                .image_url_string
                .as_deref(),
            Some("https://cdn.example.test/a.jpeg")
        );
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

    #[test]
    fn sgw_end_times_resolve_through_pacific_daylight_savings() {
        assert_eq!(
            parse_sgw_end_time("2026-12-12T10:00:00"),
            Some(Utc.with_ymd_and_hms(2026, 12, 12, 18, 0, 0).unwrap())
        );
        assert_eq!(
            parse_sgw_end_time("2026-07-01T12:00:00"),
            Some(Utc.with_ymd_and_hms(2026, 7, 1, 19, 0, 0).unwrap())
        );
        assert_eq!(
            parse_sgw_end_time("2026-03-08T01:59:00"),
            Some(Utc.with_ymd_and_hms(2026, 3, 8, 9, 59, 0).unwrap())
        );
        assert_eq!(
            parse_sgw_end_time("2026-03-08T03:00:00"),
            Some(Utc.with_ymd_and_hms(2026, 3, 8, 10, 0, 0).unwrap())
        );
        assert_eq!(
            parse_sgw_end_time("2026-11-01T01:59:00"),
            Some(Utc.with_ymd_and_hms(2026, 11, 1, 8, 59, 0).unwrap())
        );
        assert_eq!(
            parse_sgw_end_time("2026-11-01T03:00:00"),
            Some(Utc.with_ymd_and_hms(2026, 11, 1, 11, 0, 0).unwrap())
        );
        assert_eq!(parse_sgw_end_time("not a time"), None);
    }

    #[test]
    fn dashboard_rows_report_deltas_images_and_end_ordering() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "gpu".to_string();
        profile.search_text = "GPU".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let mut late = sample_item();
        late.item_id = 1001;
        late.title = "Late GPU".to_string();
        late.image_url = Some("production\\19\\Items\\a.jpeg".to_string());
        late.end_time = Some("2026-12-12T18:00:00".to_string());
        late.current_price = Some(10.0);
        late.num_bids = Some(1);

        let mut early = sample_item();
        early.item_id = 1002;
        early.title = "Early GPU".to_string();
        early.end_time = Some("2026-12-12T10:00:00".to_string());
        early.current_price = Some(20.0);
        early.num_bids = Some(2);

        let first_run_at = Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap();
        store
            .sync_search_items_for_profile(
                profile_id,
                "GPU",
                1,
                40,
                first_run_at,
                &[late.clone(), early.clone()],
            )
            .unwrap();

        late.current_price = Some(14.0);
        late.num_bids = Some(3);
        early.current_price = Some(20.0);
        early.num_bids = Some(2);
        let second_run_at = Utc.with_ymd_and_hms(2026, 12, 11, 15, 0, 0).unwrap();
        store
            .sync_search_items_for_profile(
                profile_id,
                "GPU",
                1,
                40,
                second_run_at,
                &[late.clone(), early.clone()],
            )
            .unwrap();

        store
            .upsert_watchlist_entry(1001, Some("cheap gpu"), second_run_at)
            .unwrap();

        let dashboard = store.dashboard(10).unwrap();

        assert_eq!(dashboard.profiles.len(), 1);
        assert_eq!(dashboard.profiles[0].slug, "gpu");
        assert_eq!(dashboard.profiles[0].item_count, 2);
        assert_eq!(dashboard.profiles[0].latest_run_id, Some(2));
        assert_eq!(dashboard.distinct_item_count(), 2);
        assert_eq!(dashboard.rows.len(), 2);

        let ending_soonest = &dashboard.rows[0];
        assert_eq!(ending_soonest.item_id, 1002);
        assert_eq!(ending_soonest.slug, "gpu");
        assert_eq!(ending_soonest.previous_price, Some(20.0));
        assert_eq!(ending_soonest.previous_num_bids, Some(2));
        assert_eq!(ending_soonest.first_observed_at, Some(first_run_at));
        assert_eq!(ending_soonest.item_url, item_url(1002));

        let changed = &dashboard.rows[1];
        assert_eq!(changed.item_id, 1001);
        assert_eq!(changed.current_price, Some(14.0));
        assert_eq!(changed.previous_price, Some(10.0));
        assert_eq!(changed.previous_num_bids, Some(1));
        assert_eq!(
            changed.image_url.as_deref(),
            Some("production/19/Items/a.jpeg")
        );
        assert_eq!(
            changed.end_epoch_ms,
            Some(
                Utc.with_ymd_and_hms(2026, 12, 13, 2, 0, 0)
                    .unwrap()
                    .timestamp_millis()
            )
        );
        assert!(changed.watched);
        assert_eq!(changed.watch_notes.as_deref(), Some("cheap gpu"));

        assert_eq!(dashboard.watchlist.len(), 1);
        assert_eq!(dashboard.watchlist[0].item_id, 1001);
        assert_eq!(dashboard.rows_for("gpu").len(), 2);
        assert!(dashboard.rows_for("missing").is_empty());
    }

    #[test]
    fn tmp_dump_query_body() {
        println!(
            "{}",
            serde_json::to_string_pretty(&SearchQuery::for_term("microphone", 1, 40)).unwrap()
        );
    }

    #[test]
    fn multi_word_keywords_require_every_token() {
        assert!(keyword_matches("mac mini", "Apple Mac Mini M1 8GB"));
        assert!(!keyword_matches("mac mini", "Apple MacBook Pro"));
        // `all` mode is strict: "Ring Spotlight Cam" has no literal "camera".
        assert!(!keyword_matches("ring camera", "Ring Spotlight Cam Wired"));
        // `any` mode catches the brand's real wording, at the cost of jewellery noise.
        assert!(keyword_matches_with_mode(
            "ring camera",
            "Ring Spotlight Cam Wired",
            "any"
        ));
        assert!(keyword_matches_with_mode(
            "ring camera",
            "Ring Video Doorbell 3",
            "any"
        ));
        assert!(keyword_matches_with_mode(
            "ring camera",
            "Gold Ring 14k Wedding Band",
            "any"
        ));
        assert!(!keyword_matches_with_mode(
            "mac mini",
            "Apple iPhone 15 Pro Max",
            "any"
        ));
        assert!(keyword_matches_with_mode(
            "mac mini",
            "Apple Mac Mini M1",
            "any"
        ));
        assert!(keyword_matches("apple tv", "Apple TV 4K 64GB"));
        assert!(keyword_matches("tp-link", "TP-Link Tapo C210 Pan Tilt"));
        assert!(keyword_matches(
            "blackmagic",
            "Blackmagic Design ATEM Mini Pro"
        ));
        assert!(keyword_matches(
            "atomos",
            "Atomos Ninja V 5\" Monitor Recorder"
        ));
        assert!(keyword_matches("shure", "Shure SM58 Dynamic Microphone"));
        assert!(keyword_matches("kasa", "Kasa Smart Plug Mini 4 Pack"));
        assert!(keyword_matches("canon", "Canon EOS Rebel T7 DSLR"));
    }

    #[test]
    fn detail_galleries_are_composed_and_ordered() {
        let detail = ItemDetail::from_value(serde_json::json!({
            "itemId": 42,
            "title": "Garden Hose",
            "imageServer": "https://shopgoodwillimages.azureedge.net/production/",
            "imageUrlString": "7\\Items\\a.jpg;7\\Items\\b.jpg;7\\Items\\a.jpg;7\\Items\\c.jpg"
        }))
        .unwrap();
        let urls = detail.image_urls();
        assert_eq!(
            urls,
            vec![
                "https://shopgoodwillimages.azureedge.net/production/7/Items/a.jpg",
                "https://shopgoodwillimages.azureedge.net/production/7/Items/b.jpg",
                "https://shopgoodwillimages.azureedge.net/production/7/Items/c.jpg",
            ]
        );
    }

    #[test]
    fn galleries_survive_search_resync_and_reach_the_dashboard() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "gpu".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let gallery_owner = "https://shopgoodwillimages.azureedge.net/production/19/Items/one.jpeg";
        let item = SearchItem {
            item_id: 5001,
            title: "AMD Radeon RX 6600 XT 8GB".to_string(),
            image_url: Some(gallery_owner.to_string()),
            listing_type: Some(0),
            ..sample_item()
        };
        store
            .sync_search_items_for_profile(
                profile_id,
                "gpu",
                1,
                40,
                Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap(),
                std::slice::from_ref(&item),
            )
            .unwrap();

        // Detail sync replaces the single search image with the full gallery.
        let detail = ItemDetail::from_value(serde_json::json!({
            "itemId": 5001,
            "title": "AMD Radeon RX 6600 XT 8GB",
            "imageServer": "https://shopgoodwillimages.azureedge.net/production/",
            "imageUrlString": "19\\Items\\one.jpeg;19\\Items\\two.jpeg;19\\Items\\three.jpeg",
            "endTime": "2026-12-14T19:16:00",
            "listingType": 0
        }))
        .unwrap();
        store
            .sync_item_detail(
                Utc.with_ymd_and_hms(2026, 12, 11, 10, 0, 0).unwrap(),
                &detail,
            )
            .unwrap();

        // A later search resync must not shrink the gallery back to one image.
        store
            .sync_search_items_for_profile(
                profile_id,
                "gpu",
                1,
                40,
                Utc.with_ymd_and_hms(2026, 12, 11, 11, 0, 0).unwrap(),
                &[item],
            )
            .unwrap();

        let dashboard = store.dashboard(10).unwrap();
        let row = dashboard
            .rows
            .iter()
            .find(|row| row.item_id == 5001)
            .unwrap();
        assert_eq!(row.image_urls.len(), 3);
        assert_eq!(row.image_url.as_deref(), Some(gallery_owner));
        assert_eq!(
            row.image_urls[1],
            "https://shopgoodwillimages.azureedge.net/production/19/Items/two.jpeg"
        );
        assert_eq!(row.listing_type, Some(0));
        assert!(!row.fixed_price);
    }

    #[test]
    fn dashboard_flags_fixed_price_listings() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "microphone".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let bid_now = SearchItem {
            item_id: 6001,
            title: "CAD Audio U37 USB Condenser Recording Microphone".to_string(),
            listing_type: Some(1),
            buy_now_price: Some(19.99),
            num_bids: Some(0),
            end_time: Some("2027-06-02T18:25:00".to_string()),
            ..sample_item()
        };
        let auction_with_bin = SearchItem {
            item_id: 6002,
            title: "Shure SM58 Microphone".to_string(),
            listing_type: Some(2),
            buy_now_price: Some(29.99),
            num_bids: Some(0),
            ..sample_item()
        };
        let auction = SearchItem {
            item_id: 6003,
            title: "Sennheiser MD421 Microphone".to_string(),
            listing_type: Some(0),
            ..sample_item()
        };
        store
            .sync_search_items_for_profile(
                profile_id,
                "microphone",
                1,
                40,
                Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap(),
                &[bid_now, auction_with_bin, auction],
            )
            .unwrap();

        let dashboard = store.dashboard(10).unwrap();
        let fixed = dashboard.rows.iter().find(|r| r.item_id == 6001).unwrap();
        let hybrid = dashboard.rows.iter().find(|r| r.item_id == 6002).unwrap();
        let live = dashboard.rows.iter().find(|r| r.item_id == 6003).unwrap();
        assert!(fixed.fixed_price);
        assert!(!hybrid.fixed_price);
        assert!(!live.fixed_price);
        assert_eq!(hybrid.listing_type, Some(2));
        assert_eq!(live.listing_type, Some(0));
    }

    #[test]
    fn profile_sort_can_be_retargeted() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "gpu".to_string();
        profile.sort_column = "1".to_string();
        profile.sort_descending = true;
        store.create_tracked_profile(&profile).unwrap();

        assert!(store.set_profile_sort("gpu", "1", false).unwrap());
        let stored = store.get_tracked_profile_by_slug("gpu").unwrap().unwrap();
        assert_eq!(stored.sort_column, "1");
        assert!(!stored.sort_descending);
        let query = stored.to_query(1);
        assert_eq!(query.sort_descending, "false");
        assert!(!store.set_profile_sort("missing", "1", false).unwrap());
    }

    #[test]
    fn keyword_relevance_rejects_substring_noise() {
        assert!(keyword_matches(
            "AMD",
            "AMD Radeon HD 6870 1GB GDDR5 Graphics Card"
        ));
        assert!(keyword_matches("AMD", "Lot of AMD Ryzen CPU coolers"));
        assert!(keyword_matches("Microphone", "Shure SM58 Microphones Pair"));
        assert!(keyword_matches(
            "gpu",
            "EVGA GeForce GTX 760 GPU Graphics Card"
        ));
        assert!(!keyword_matches("AMD", "Kurt Geiger Camden Boston Bag"));
        assert!(!keyword_matches(
            "AMD",
            "Mens Crevo Camden CV1217-004 Boots"
        ));
        assert!(!keyword_matches("GPU", "Gatorade Bottle"));
        assert!(keyword_matches("", "anything at all"));
    }

    #[test]
    fn dashboard_flags_rows_the_api_matched_loosely() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "amd".to_string();
        profile.search_text = "AMD".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let real = SearchItem {
            item_id: 2001,
            title: "AMD Radeon RX 580 8GB".to_string(),
            ..sample_item()
        };
        let noise = SearchItem {
            item_id: 2002,
            title: "Kurt Geiger Camden Boston Bag".to_string(),
            ..sample_item()
        };

        store
            .sync_search_items_for_profile(
                profile_id,
                "AMD",
                1,
                40,
                Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap(),
                &[real, noise],
            )
            .unwrap();

        let dashboard = store.dashboard(10).unwrap();
        let real_row = dashboard.rows.iter().find(|r| r.item_id == 2001).unwrap();
        let noise_row = dashboard.rows.iter().find(|r| r.item_id == 2002).unwrap();
        assert!(real_row.matches_keyword);
        assert!(!noise_row.matches_keyword);
    }

    #[test]
    fn watched_flag_does_not_require_notes() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "ptz".to_string();
        profile.search_text = "PTZ".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let item = SearchItem {
            item_id: 3001,
            title: "PTZ Camera 20x Optical Zoom".to_string(),
            ..sample_item()
        };
        store
            .sync_search_items_for_profile(
                profile_id,
                "PTZ",
                1,
                40,
                Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap(),
                &[item],
            )
            .unwrap();
        store
            .upsert_watchlist_entry(
                3001,
                None,
                Utc.with_ymd_and_hms(2026, 12, 11, 10, 0, 0).unwrap(),
            )
            .unwrap();

        let dashboard = store.dashboard(10).unwrap();
        assert_eq!(dashboard.rows.len(), 1);
        assert!(dashboard.rows[0].watched);
        assert_eq!(dashboard.rows[0].watch_notes, None);

        let review = store.latest_profile_review("ptz", None, 10).unwrap();
        assert!(review[0].watched);
        assert_eq!(review[0].watch_notes, None);
        assert_eq!(dashboard.watchlist.len(), 1);
    }

    #[test]
    fn ignored_items_round_trip_and_supersede_watches() {
        let mut store = Store::open(":memory:").unwrap();
        let profile_id = store.create_tracked_profile(&sample_profile()).unwrap();
        let observed_at = Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap();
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
            .upsert_watchlist_entry(271987397, None, observed_at)
            .unwrap();
        assert_eq!(store.watchlist_item_ids().unwrap(), vec![271987397]);

        // Ignoring the same item should drop the watch intent.
        store
            .upsert_ignored_item(271987397, Some("battery not included"), observed_at)
            .unwrap();
        assert!(store.watchlist_item_ids().unwrap().is_empty());
        assert_eq!(store.ignored_item_ids().unwrap(), vec![271987397]);

        let dashboard = store.dashboard(10).unwrap();
        let ignored_row = dashboard
            .rows
            .iter()
            .find(|row| row.item_id == 271987397)
            .unwrap();
        assert!(ignored_row.ignored);
        assert!(!ignored_row.watched);
        assert_eq!(
            ignored_row.ignore_reason.as_deref(),
            Some("battery not included")
        );
        assert_eq!(dashboard.ignored.len(), 1);
        assert_eq!(dashboard.ignored[0].item_id, 271987397);
        assert_eq!(dashboard.ignored[0].title, "Lenovo ThinkPad T14 Gen 2");

        // Watching again should clear the ignore intent.
        store
            .upsert_watchlist_entry(271987397, Some("worth a look"), observed_at)
            .unwrap();
        assert!(store.ignored_item_ids().unwrap().is_empty());
        let dashboard = store.dashboard(10).unwrap();
        let watched_row = dashboard
            .rows
            .iter()
            .find(|row| row.item_id == 271987397)
            .unwrap();
        assert!(watched_row.watched);
        assert!(!watched_row.ignored);

        assert!(!store.remove_ignored_item(271978024).unwrap());
        store
            .upsert_ignored_item(271978024, None, observed_at)
            .unwrap();
        assert!(store.remove_ignored_item(271978024).unwrap());
    }

    #[test]
    fn item_specs_mine_gpu_memory_labelled_fields_and_sizes() {
        let title = "QTHREE GT210 1GB DDR3 & VisionTek Radeon HD 5450 GPU";
        let description = "Two video cards. Memory Size: 2 GB. Memory: 2GB GDDR5. \
            Tested working, includes low profile brackets. Interface: PCIe x16.";
        let specs = ItemSpecs::mine(title, description, "VisionTek,QTHREE", "");

        assert_eq!(specs.vram_gb, Some(2));
        assert_eq!(specs.memory_kind.as_deref(), Some("GDDR5"));
        assert!(specs.description_available);
        assert!(specs.capacities.iter().any(|token| token == "2 GB"));
        assert!(specs.capacities.iter().any(|token| token == "1 GB"));
        assert!(
            specs
                .notes
                .iter()
                .any(|note| note.label == "Memory Size" && note.value == "2 GB")
        );
        assert_eq!(specs.condition.as_deref(), Some("Tested working"));
        assert!(specs.connectivity.iter().any(|port| port == "PCIe"));
        assert_eq!(specs.brand.as_deref(), Some("VisionTek"));
        let chips = specs.chips();
        assert!(
            chips
                .iter()
                .any(|chip| chip.label == "VRAM" && chip.value == "2 GB")
        );
    }

    #[test]
    fn item_specs_mine_camera_condition_and_title_only_rows() {
        let specs = ItemSpecs::mine(
            "PTZ Camera 20x Optical Zoom 2MP 1080p PoE IP Security",
            "Untested unit, no power supply. Sensor: 1/2.8\" CMOS. Zoom: 20x optical.",
            "",
            "",
        );
        assert_eq!(specs.optical_zoom, Some(20));
        assert_eq!(specs.megapixels, Some(2.0));
        assert_eq!(specs.resolution.as_deref(), Some("1080p"));
        assert!(specs.connectivity.iter().any(|port| port == "PoE"));
        assert_eq!(specs.condition.as_deref(), Some("Untested"));

        // No detail snapshot: title-only mining still surfaces sizes and brands.
        let title_only = ItemSpecs::mine("EVGA GeForce GTX 760 2GB GDDR5 GPU", "", "", "");
        assert_eq!(title_only.vram_gb, Some(2));
        assert_eq!(title_only.brand.as_deref(), Some("EVGA"));
        assert_eq!(title_only.model.as_deref(), Some("GTX 760"));
        assert!(title_only.capacities.iter().any(|token| token == "2 GB"));
        assert!(!title_only.description_available);
    }

    #[test]
    fn latest_item_specs_reads_from_detail_snapshots() {
        let mut store = Store::open(":memory:").unwrap();
        let fetched_at = Utc.with_ymd_and_hms(2026, 12, 11, 10, 0, 0).unwrap();
        assert!(store.latest_item_specs(271987397).unwrap().is_none());
        assert_eq!(store.detail_fetched_at(271987397).unwrap(), None);

        store
            .sync_item_detail(fetched_at, &sample_specs_detail())
            .unwrap();

        assert_eq!(
            store.detail_fetched_at(271987397).unwrap(),
            Some(fetched_at)
        );
        let specs = store.latest_item_specs(271987397).unwrap().unwrap();
        assert_eq!(specs.cpu_model.as_deref(), Some("Intel Core i5-10500T"));
        assert_eq!(specs.memory_gb, Some(16));
        assert_eq!(specs.storage_gb, Some(512));
    }

    #[test]
    fn multi_page_syncs_are_read_as_one_batch() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "amd".to_string();
        profile.search_text = "AMD".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let page_one = SearchItem {
            item_id: 7001,
            title: "AMD Radeon RX 580 8GB".to_string(),
            ..sample_item()
        };
        let page_two = SearchItem {
            item_id: 7002,
            title: "AMD Radeon RX 6600 XT 8GB".to_string(),
            ..sample_item()
        };
        let page_three = SearchItem {
            item_id: 7003,
            title: "AMD Ryzen 5 3600 CPU".to_string(),
            ..sample_item()
        };

        // Three pages carrying one batch id belong to a single collection pass.
        let started = Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap();
        for (page, item) in [(1, page_one), (2, page_two), (3, page_three)] {
            store
                .sync_search_items_for_profile_batch(
                    profile_id,
                    Some("amd-pass-1"),
                    "AMD",
                    page,
                    40,
                    started + chrono::Duration::seconds(i64::from(page) * 5),
                    &[item],
                )
                .unwrap();
        }

        let dashboard = store.dashboard(10).unwrap();
        assert_eq!(dashboard.rows.len(), 3);
        assert_eq!(dashboard.profiles[0].item_count, 3);
        assert_eq!(store.latest_profile_item_ids("amd", 10).unwrap().len(), 3);
        let review = store.latest_profile_review("amd", None, 10).unwrap();
        assert_eq!(review.len(), 3);

        // A new batch replaces the view rather than merging with it — even when
        // it runs seconds later (e.g. after a category change), which the old
        // time-window grouping got wrong.
        let later = started + chrono::Duration::seconds(30);
        let fresh = SearchItem {
            item_id: 7004,
            title: "AMD Radeon VII 16GB".to_string(),
            ..sample_item()
        };
        store
            .sync_search_items_for_profile_batch(
                profile_id,
                Some("amd-pass-2"),
                "AMD",
                1,
                40,
                later,
                &[fresh],
            )
            .unwrap();
        let dashboard = store.dashboard(10).unwrap();
        assert_eq!(dashboard.rows.len(), 1);
        assert_eq!(dashboard.rows[0].item_id, 7004);

        // Diffs compare whole batches, not single pages.
        let diff = store.latest_profile_diff("amd", None, 20).unwrap().unwrap();
        assert_eq!(diff.new_items.len(), 1);
        assert_eq!(diff.disappeared_items.len(), 3);
    }

    #[test]
    fn item_review_detail_bundles_state_detail_bids_and_flags() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "gpu".to_string();
        let profile_id = store.create_tracked_profile(&profile).unwrap();

        let item = SearchItem {
            item_id: 9001,
            title: "EVGA GeForce GTX 760 GPU 2GB GDDR5".to_string(),
            listing_type: Some(0),
            ..sample_item()
        };
        store
            .sync_search_items_for_profile_batch(
                profile_id,
                Some("gpu-pass-1"),
                "GPU",
                1,
                40,
                Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap(),
                std::slice::from_ref(&item),
            )
            .unwrap();

        assert!(store.item_review_detail(9001).unwrap().is_some());
        let before_detail = store.item_review_detail(9001).unwrap().unwrap();
        assert!(before_detail.description.is_none());
        assert_eq!(before_detail.latest_detail_fetched_at, None);
        assert!(before_detail.bid_history.is_empty());
        assert_eq!(before_detail.profiles, vec!["gpu".to_string()]);

        store
            .sync_item_detail(
                Utc.with_ymd_and_hms(2026, 12, 11, 10, 0, 0).unwrap(),
                &sample_specs_detail(),
            )
            .unwrap();
        store
            .upsert_watchlist_entry(271987397, Some("check the fans"), Utc::now())
            .unwrap();

        let detail = store.item_review_detail(271987397).unwrap().unwrap();
        assert_eq!(detail.title, "Dell OptiPlex 3090 Micro Desktop");
        assert_eq!(detail.item_url, item_url(271987397));
        assert!(detail.description.is_some());
        assert!(detail.latest_detail_fetched_at.is_some());
        assert!(!detail.image_urls.is_empty());
        assert!(!detail.bid_history.is_empty());
        assert!(detail.watched);
        assert_eq!(detail.watch_notes.as_deref(), Some("check the fans"));
        assert!(!detail.ignored);
        assert_eq!(detail.specs.memory_gb, Some(16));
        assert_eq!(detail.specs.storage_gb, Some(512));
        assert!(!detail.fixed_price);
        assert!(detail.profiles.is_empty());

        store
            .upsert_ignored_item(271987397, Some("no charger"), Utc::now())
            .unwrap();
        let ignored = store.item_review_detail(271987397).unwrap().unwrap();
        assert!(ignored.ignored);
        assert!(!ignored.watched);
        assert_eq!(ignored.ignore_reason.as_deref(), Some("no charger"));

        assert!(store.item_review_detail(424242).unwrap().is_none());
    }

    #[test]
    fn dashboard_tolerates_profiles_without_runs() {
        let mut store = Store::open(":memory:").unwrap();
        let mut profile = sample_profile();
        profile.slug = "ptz".to_string();
        store.create_tracked_profile(&profile).unwrap();

        let dashboard = store.dashboard(10).unwrap();
        assert_eq!(dashboard.profiles.len(), 1);
        assert_eq!(dashboard.profiles[0].item_count, 0);
        assert_eq!(dashboard.profiles[0].latest_run_id, None);
        assert!(dashboard.rows.is_empty());
    }
}
