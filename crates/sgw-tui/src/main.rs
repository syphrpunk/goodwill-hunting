//! `sgw-tui` — terminal dashboard over the same SQLite store as `sgw`.
//!
//! Read-mostly by design. Writes are limited to deliberate actions — watchlist and
//! ignore toggles, syncing the current keyword, refreshing one item's detail, and
//! running due profiles — and every one of them goes through the same `sgw-core`
//! store methods the CLI uses. Network work runs on a worker thread with its own
//! store connection; the UI thread reloads afterwards.

use anyhow::Context;
use chrono::Utc;
use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    Frame, Terminal,
    backend::{CrosstermBackend, TestBackend},
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Tabs, Wrap},
};
use sgw_core::{
    ApiClient, Dashboard, DashboardRow, ItemReviewDetail, Store, default_db_path, item_url,
};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const ROW_LIMIT: u32 = 200;
const ACCENT: Color = Color::Rgb(79, 209, 165);
const MUTED: Color = Color::Rgb(139, 154, 168);
const WARN: Color = Color::Rgb(240, 180, 41);
const DANGER: Color = Color::Rgb(255, 107, 107);
const NEW: Color = Color::Rgb(126, 231, 135);

#[derive(Debug, Parser)]
#[command(
    name = "sgw-tui",
    about = "Terminal dashboard for tracked ShopGoodwill keywords"
)]
struct Options {
    #[arg(long, default_value_t = default_db_path())]
    db: String,
    #[arg(long, default_value_t = ROW_LIMIT)]
    limit: u32,
    /// Render one frame headlessly and print it (no terminal required).
    #[arg(long, default_value_t = false)]
    snapshot: bool,
    #[arg(long, default_value_t = 150)]
    width: u16,
    #[arg(long, default_value_t = 36)]
    height: u16,
}

struct App {
    db: String,
    limit: u32,
    dashboard: Dashboard,
    tab: usize,
    table_state: TableState,
    only_relevant: bool,
    show_ignored: bool,
    status: String,
    /// Background job (sync / detail refresh / due run) reporting a status line.
    pending: Option<Receiver<String>>,
    /// Drilldown for the selected item, loaded lazily from the store.
    detail: Option<ItemReviewDetail>,
    detail_item_id: Option<i64>,
    show_bids: bool,
    show_profiles: bool,
    profile_cursor: usize,
    quit: bool,
}

impl App {
    fn new(db: String, limit: u32) -> anyhow::Result<Self> {
        let dashboard = Store::open(&db)
            .with_context(|| format!("opening db at {db}"))?
            .dashboard(limit)?;
        let mut app = Self {
            db,
            limit,
            dashboard,
            tab: 0,
            table_state: TableState::default(),
            only_relevant: true,
            show_ignored: false,
            status: "loaded".to_string(),
            pending: None,
            detail: None,
            detail_item_id: None,
            show_bids: true,
            show_profiles: false,
            profile_cursor: 0,
            quit: false,
        };
        app.table_state.select(Some(0));
        Ok(app)
    }

    fn reload(&mut self) -> anyhow::Result<()> {
        self.dashboard = Store::open(&self.db)
            .with_context(|| format!("opening db at {}", self.db))?
            .dashboard(self.limit)?;
        let rows = self.current_rows();
        let selected = self.table_state.selected().unwrap_or(0);
        self.table_state.select(if rows.is_empty() {
            None
        } else {
            Some(selected.min(rows.len() - 1))
        });
        Ok(())
    }

    fn tab_count(&self) -> usize {
        self.dashboard.profiles.len() + 2
    }

    fn on_ignored_tab(&self) -> bool {
        self.tab + 1 == self.tab_count()
    }

    fn on_watchlist_tab(&self) -> bool {
        self.tab + 2 == self.tab_count()
    }

    fn current_profile(&self) -> Option<&sgw_core::DashboardProfile> {
        if self.on_watchlist_tab() || self.on_ignored_tab() {
            None
        } else {
            self.dashboard.profiles.get(self.tab)
        }
    }

    fn current_tab_len(&self) -> usize {
        if self.on_watchlist_tab() {
            self.dashboard.watchlist.len()
        } else if self.on_ignored_tab() {
            self.dashboard.ignored.len()
        } else {
            self.current_rows().len()
        }
    }

    fn current_rows(&self) -> Vec<DashboardRow> {
        let Some(profile) = self.current_profile() else {
            return Vec::new();
        };
        let mut rows: Vec<DashboardRow> = self
            .dashboard
            .rows
            .iter()
            .filter(|row| row.slug == profile.slug)
            .filter(|row| self.show_ignored || !row.ignored)
            .filter(|row| !self.only_relevant || row.matches_keyword)
            .cloned()
            .collect();
        rows.sort_by_key(|row| row.end_epoch_ms.unwrap_or(i64::MAX));
        rows
    }

    fn selected_row(&self) -> Option<DashboardRow> {
        let rows = self.current_rows();
        self.table_state
            .selected()
            .and_then(|index| rows.get(index).cloned())
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self.current_tab_len();
        if len == 0 {
            self.table_state.select(None);
            return;
        }
        let current = self.table_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, len as isize - 1);
        self.table_state.select(Some(next as usize));
    }

    fn jump(&mut self, to_end: bool) {
        let len = self.current_tab_len();
        if len == 0 {
            self.table_state.select(None);
        } else {
            self.table_state
                .select(Some(if to_end { len - 1 } else { 0 }));
        }
    }

    fn toggle_watch(&mut self) -> anyhow::Result<()> {
        let Some(row) = self.selected_row() else {
            return Ok(());
        };
        let mut store = Store::open(&self.db)?;
        if row.watched {
            store.remove_watchlist_entry(row.item_id)?;
            self.status = format!("unwatched {}", row.item_id);
        } else {
            store.upsert_watchlist_entry(row.item_id, None, Utc::now())?;
            self.status = format!("watched {}", row.item_id);
        }
        self.reload()
    }

    fn toggle_ignore(&mut self) -> anyhow::Result<()> {
        if self.on_ignored_tab() {
            let item_id = self
                .table_state
                .selected()
                .and_then(|index| self.dashboard.ignored.get(index))
                .map(|row| row.item_id);
            let Some(item_id) = item_id else {
                return Ok(());
            };
            let mut store = Store::open(&self.db)?;
            store.remove_ignored_item(item_id)?;
            self.status = format!("unignored {item_id}");
            return self.reload();
        }
        let Some(row) = self.selected_row() else {
            return Ok(());
        };
        let mut store = Store::open(&self.db)?;
        if row.ignored {
            store.remove_ignored_item(row.item_id)?;
            self.status = format!("unignored {}", row.item_id);
        } else {
            store.upsert_ignored_item(row.item_id, None, Utc::now())?;
            self.status = format!(
                "ignoring {} ({} hidden)",
                row.item_id,
                row.specs.chips.len()
            );
        }
        self.reload()
    }

    fn spawn_job(&mut self, label: &str, job: impl FnOnce() -> String + Send + 'static) {
        if self.pending.is_some() {
            self.status = "a job is already running".to_string();
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
        self.pending = Some(rx);
        self.status = format!("{label} …");
    }

    /// Item under the cursor on whichever tab is active.
    fn selected_item_id(&self) -> Option<i64> {
        if self.on_watchlist_tab() {
            self.table_state
                .selected()
                .and_then(|index| self.dashboard.watchlist.get(index))
                .map(|row| row.item_id)
        } else if self.on_ignored_tab() {
            self.table_state
                .selected()
                .and_then(|index| self.dashboard.ignored.get(index))
                .map(|row| row.item_id)
        } else {
            self.selected_row().map(|row| row.item_id)
        }
    }

    /// Load the drilldown for the selected item when the selection moved.
    fn sync_detail_cache(&mut self) -> anyhow::Result<()> {
        let Some(item_id) = self.selected_item_id() else {
            self.detail = None;
            self.detail_item_id = None;
            return Ok(());
        };
        if self.detail_item_id == Some(item_id) && self.detail.is_some() {
            return Ok(());
        }
        let store = Store::open(&self.db)?;
        self.detail = store.item_review_detail(item_id)?;
        self.detail_item_id = Some(item_id);
        Ok(())
    }

    fn start_sync(&mut self) {
        let Some(profile) = self.current_profile().cloned() else {
            self.status = "select a keyword tab to sync".to_string();
            return;
        };
        let db = self.db.clone();
        let slug = profile.slug.clone();
        self.spawn_job(&format!("syncing {}", profile.label), move || {
            sync_profile_worker(&db, &slug)
        });
    }

    fn start_detail_refresh(&mut self) {
        let Some(item_id) = self.selected_item_id() else {
            self.status = "nothing selected".to_string();
            return;
        };
        let db = self.db.clone();
        self.spawn_job(&format!("refreshing detail for {item_id}"), move || {
            refresh_detail_worker(&db, item_id)
        });
    }

    fn start_due_sync(&mut self) {
        let db = self.db.clone();
        self.spawn_job("syncing due profiles", move || due_sync_worker(&db));
    }

    fn poll_job(&mut self) -> anyhow::Result<()> {
        let Some(rx) = &self.pending else {
            return Ok(());
        };
        let Ok(message) = rx.try_recv() else {
            return Ok(());
        };
        self.pending = None;
        self.status = message;
        self.detail_item_id = None; // force a drilldown reload after the job
        self.reload()?;
        self.sync_detail_cache()?;
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) -> anyhow::Result<()> {
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc => {
                if self.show_profiles {
                    self.show_profiles = false;
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Tab => {
                self.tab = (self.tab + 1) % self.tab_count();
                self.table_state.select(Some(0));
            }
            KeyCode::BackTab => {
                self.tab = (self.tab + self.tab_count() - 1) % self.tab_count();
                self.table_state.select(Some(0));
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.tab = (self.tab + 1) % self.tab_count();
                self.table_state.select(Some(0));
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.tab = (self.tab + self.tab_count() - 1) % self.tab_count();
                self.table_state.select(Some(0));
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if self.show_profiles {
                    let last = self.dashboard.profiles.len().saturating_sub(1);
                    self.profile_cursor = (self.profile_cursor + 1).min(last);
                } else {
                    self.move_selection(1);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.show_profiles {
                    self.profile_cursor = self.profile_cursor.saturating_sub(1);
                } else {
                    self.move_selection(-1);
                }
            }
            KeyCode::Char('g') | KeyCode::Home => self.jump(false),
            KeyCode::Char('G') | KeyCode::End => self.jump(true),
            KeyCode::Char('w') => self.toggle_watch()?,
            KeyCode::Char('i') => self.toggle_ignore()?,
            KeyCode::Char('o') => {
                self.show_ignored = !self.show_ignored;
                self.status = if self.show_ignored {
                    "showing ignored items inline".to_string()
                } else {
                    "hiding ignored items".to_string()
                };
                self.reload()?;
            }
            KeyCode::Char('r') => {
                self.reload()?;
                self.status = "reloaded from store".to_string();
            }
            KeyCode::Char('s') => self.start_sync(),
            KeyCode::Char('d') => self.start_detail_refresh(),
            KeyCode::Char('D') => self.start_due_sync(),
            KeyCode::Char('b') => {
                self.show_bids = !self.show_bids;
                self.status = if self.show_bids {
                    "bid history pane on".to_string()
                } else {
                    "bid history pane off".to_string()
                };
            }
            KeyCode::Char('p') => {
                self.show_profiles = !self.show_profiles;
                if self.show_profiles && !self.on_watchlist_tab() && !self.on_ignored_tab() {
                    self.profile_cursor = self.tab;
                }
                self.status = if self.show_profiles {
                    "profile list: j/k to move, enter to open, esc to close".to_string()
                } else {
                    "profile list closed".to_string()
                };
            }
            KeyCode::Enter => {
                if self.show_profiles {
                    self.tab = self.profile_cursor.min(self.tab_count().saturating_sub(1));
                    self.table_state.select(Some(0));
                    self.show_profiles = false;
                    self.detail_item_id = None;
                }
            }
            KeyCode::Char('f') => {
                self.only_relevant = !self.only_relevant;
                self.status = if self.only_relevant {
                    "keyword match filter on".to_string()
                } else {
                    "keyword match filter off (showing loose matches)".to_string()
                };
                self.reload()?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// Pages fetched per profile when syncing from the TUI (matches the CLI default).
const TUI_SYNC_PAGES: u32 = 3;

fn sync_profile_worker(db: &str, slug: &str) -> String {
    let result = (|| -> anyhow::Result<String> {
        let mut store = Store::open(db)?;
        let profile = store
            .get_tracked_profile_by_slug(slug)?
            .with_context(|| format!("no tracked profile {slug}"))?;
        let api = ApiClient::new()?;
        let observed_at = Utc::now();
        let batch = format!("tui-{}-{}", observed_at.timestamp_millis(), profile.slug);
        let (mut new_items, mut observations) = (0usize, 0usize);
        for page in 1..=TUI_SYNC_PAGES {
            let items = api.search(&profile.to_query(page))?;
            let summary = store.sync_search_items_for_profile_batch(
                profile.id,
                Some(&batch),
                &profile.search_text,
                page,
                profile.page_size,
                observed_at,
                &items,
            )?;
            new_items += summary.inserted_items;
            observations += summary.recorded_observations;
        }
        Ok(format!(
            "synced {slug} ({TUI_SYNC_PAGES} pages): {new_items} new, {observations} observations"
        ))
    })();
    result.unwrap_or_else(|err| format!("sync failed: {err:#}"))
}

fn refresh_detail_worker(db: &str, item_id: i64) -> String {
    let result = (|| -> anyhow::Result<String> {
        let mut store = Store::open(db)?;
        let api = ApiClient::new()?;
        let detail = api.item_detail(item_id)?;
        let summary = store.sync_item_detail(Utc::now(), &detail)?;
        Ok(format!(
            "refreshed item {item_id} (snapshot {})",
            summary.snapshot_id
        ))
    })();
    result.unwrap_or_else(|err| format!("detail refresh failed: {err:#}"))
}

fn due_sync_worker(db: &str) -> String {
    let result = (|| -> anyhow::Result<String> {
        let mut store = Store::open(db)?;
        let api = ApiClient::new()?;
        let due = store.due_tracked_profiles(Utc::now())?;
        if due.is_empty() {
            return Ok("no profiles are due".to_string());
        }
        let (mut profiles, mut new_items, mut observations) = (0usize, 0usize, 0usize);
        for profile in due {
            profiles += 1;
            let observed_at = Utc::now();
            let batch = format!(
                "tui-due-{}-{}",
                observed_at.timestamp_millis(),
                profile.slug
            );
            for page in 1..=TUI_SYNC_PAGES {
                let items = api.search(&profile.to_query(page))?;
                let summary = store.sync_search_items_for_profile_batch(
                    profile.id,
                    Some(&batch),
                    &profile.search_text,
                    page,
                    profile.page_size,
                    observed_at,
                    &items,
                )?;
                new_items += summary.inserted_items;
                observations += summary.recorded_observations;
            }
        }
        Ok(format!(
            "ran {profiles} due profile(s): {new_items} new, {observations} observations"
        ))
    })();
    result.unwrap_or_else(|err| format!("due sync failed: {err:#}"))
}

fn main() -> anyhow::Result<()> {
    let options = Options::parse();
    let mut app = App::new(options.db, options.limit)?;

    if options.snapshot {
        let backend = TestBackend::new(options.width, options.height);
        let mut terminal = Terminal::new(backend)?;
        terminal.draw(|frame| draw(frame, &mut app))?;
        let buffer = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            let mut line = String::new();
            for x in 0..buffer.area.width {
                line.push_str(buffer.cell((x, y)).map(|cell| cell.symbol()).unwrap_or(" "));
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
        print!("{out}");
        return Ok(());
    }

    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stdout()))?;
    crossterm::terminal::enable_raw_mode()?;
    crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)?;

    let result = run(&mut terminal, &mut app);

    crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen)?;
    crossterm::terminal::disable_raw_mode()?;
    result
}

fn run(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) -> anyhow::Result<()> {
    while !app.quit {
        terminal.draw(|frame| draw(frame, app))?;
        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.handle_key(key)?;
        }
        app.poll_job()?;
        app.sync_detail_cache()?;
    }
    Ok(())
}

fn draw(frame: &mut Frame, app: &mut App) {
    let bids_height = if app.show_bids
        && app
            .detail
            .as_ref()
            .map(|detail| !detail.bid_history.is_empty())
            .unwrap_or(false)
    {
        8
    } else {
        0
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Min(5),
            Constraint::Length(9),
            Constraint::Length(bids_height),
            Constraint::Length(1),
        ])
        .split(frame.area());

    draw_header(frame, app, chunks[0]);
    draw_tabs(frame, app, chunks[1]);
    if app.show_profiles {
        draw_profiles(frame, app, chunks[2]);
    } else if app.on_watchlist_tab() {
        draw_watchlist(frame, app, chunks[2]);
    } else if app.on_ignored_tab() {
        draw_ignored(frame, app, chunks[2]);
    } else {
        draw_table(frame, app, chunks[2]);
    }
    draw_detail(frame, app, chunks[3]);
    if bids_height > 0 {
        draw_bids(frame, app, chunks[4]);
    }
    draw_footer(frame, app, chunks[5]);
}

fn draw_profiles(frame: &mut Frame, app: &mut App, area: Rect) {
    let header = Row::new(vec![
        Cell::from("keyword"),
        Cell::from("slug"),
        Cell::from("search"),
        Cell::from("category"),
        Cell::from("every"),
        Cell::from("last run"),
        Cell::from("rows"),
        Cell::from("relevance"),
    ])
    .style(Style::default().fg(MUTED).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .dashboard
        .profiles
        .iter()
        .map(|profile| {
            Row::new(vec![
                Cell::from(truncate(&profile.label, 22)),
                Cell::from(profile.slug.clone()),
                Cell::from(truncate(
                    if profile.search_text.is_empty() {
                        "(category feed)"
                    } else {
                        &profile.search_text
                    },
                    18,
                )),
                Cell::from(
                    app.dashboard
                        .rows
                        .iter()
                        .find(|row| row.slug == profile.slug)
                        .and_then(|row| row.category_name.clone())
                        .unwrap_or_else(|| "-".to_string()),
                ),
                Cell::from(
                    profile
                        .schedule_every_hours
                        .map(|hours| format!("{hours}h"))
                        .unwrap_or_else(|| "-".to_string()),
                ),
                Cell::from(
                    profile
                        .latest_run_at
                        .map(|at| describe_ago(at.timestamp_millis()))
                        .unwrap_or_else(|| "never".to_string()),
                ),
                Cell::from(profile.item_count.to_string()),
                Cell::from(profile.relevance_mode.clone()),
            ])
        })
        .collect();

    let mut state = TableState::default();
    state.select(Some(app.profile_cursor));
    let table = Table::new(
        rows,
        [
            Constraint::Length(24),
            Constraint::Length(16),
            Constraint::Length(20),
            Constraint::Min(14),
            Constraint::Length(7),
            Constraint::Length(10),
            Constraint::Length(6),
            Constraint::Length(10),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(ACCENT))
            .title(format!(
                " profiles · {} · enter to open, esc to close ",
                app.dashboard.profiles.len()
            )),
    )
    .row_highlight_style(
        Style::default()
            .bg(Color::Rgb(22, 32, 43))
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▶ ");
    frame.render_stateful_widget(table, area, &mut state);
}

fn draw_bids(frame: &mut Frame, app: &App, area: Rect) {
    let Some(detail) = app.detail.as_ref() else {
        return;
    };
    let mut title = format!(" bid history · {} rows ", detail.bid_history.len());
    if let Some(diff) = detail.bid_history_diff.as_ref() {
        title = format!(
            " bid history · {} rows · {} new since previous snapshot · price {} → {} ",
            detail.bid_history.len(),
            diff.new_bid_count,
            format_price(diff.previous_current_price),
            format_price(diff.latest_current_price),
        );
    }

    let rows: Vec<Row> = detail
        .bid_history
        .iter()
        .map(|bid| {
            Row::new(vec![
                Cell::from(bid.ordinal.to_string()),
                Cell::from(format_price(bid.amount)),
                Cell::from(bid.bidder_name.clone().unwrap_or_else(|| "-".to_string())),
                Cell::from(bid.bid_time.clone().unwrap_or_else(|| "-".to_string())),
                Cell::from(
                    bid.quantity
                        .map(|qty| qty.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                ),
                Cell::from(if bid.buy_now == Some(true) {
                    "buy now"
                } else {
                    ""
                }),
            ])
        })
        .collect();

    let header = Row::new(vec![
        Cell::from("#"),
        Cell::from("amount"),
        Cell::from("bidder"),
        Cell::from("time"),
        Cell::from("qty"),
        Cell::from("type"),
    ])
    .style(Style::default().fg(MUTED).add_modifier(Modifier::BOLD));

    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Length(10),
            Constraint::Length(14),
            Constraint::Length(26),
            Constraint::Length(5),
            Constraint::Min(8),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(36, 49, 61)))
            .title(title),
    );
    frame.render_widget(table, area);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let watched = app
        .dashboard
        .rows
        .iter()
        .filter(|row| row.watched)
        .map(|row| row.item_id)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let last_run = app
        .dashboard
        .profiles
        .iter()
        .filter_map(|p| p.latest_run_at)
        .max();
    let line = Line::from(vec![
        Span::styled(
            " sgw ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled("goodwill hunting  ", Style::default().fg(MUTED)),
        Span::styled(
            format!(
                "{} items · {} watched · ",
                app.dashboard.rows.len(),
                watched
            ),
            Style::default().fg(Color::Gray),
        ),
        Span::styled(
            match last_run {
                Some(at) => format!("last sync {}  ", describe_ago(at.timestamp_millis())),
                None => "never synced  ".to_string(),
            },
            Style::default().fg(MUTED),
        ),
        Span::styled(&app.status, Style::default().fg(WARN)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_tabs(frame: &mut Frame, app: &App, area: Rect) {
    let mut titles: Vec<Line> = app
        .dashboard
        .profiles
        .iter()
        .map(|profile| {
            let count = app
                .dashboard
                .rows
                .iter()
                .filter(|row| {
                    row.slug == profile.slug && (!app.only_relevant || row.matches_keyword)
                })
                .count();
            Line::from(format!(" {} {} ", profile.label, count))
        })
        .collect();
    titles.push(Line::from(format!(
        " ★ Watchlist {} ",
        app.dashboard.watchlist.len()
    )));
    titles.push(Line::from(format!(
        " ⊘ Ignored {} ",
        app.dashboard.ignored.len()
    )));

    // Keep the tab bar usable with ~20 keywords: show a window around the selection.
    let max_tabs = ((area.width as usize) / 16).max(3);
    let (start, end) = if titles.len() <= max_tabs {
        (0, titles.len())
    } else {
        let start = app
            .tab
            .saturating_sub(max_tabs / 2)
            .min(titles.len() - max_tabs);
        (start, start + max_tabs)
    };
    let mut windowed: Vec<Line> = Vec::new();
    if start > 0 {
        windowed.push(Line::from(format!(" ‹{} ", start)));
    }
    windowed.extend(titles[start..end].iter().cloned());
    if end < titles.len() {
        windowed.push(Line::from(format!(" {}› ", titles.len() - end)));
    }

    let tabs = Tabs::new(windowed)
        .select(app.tab.saturating_sub(start) + usize::from(start > 0))
        .highlight_style(
            Style::default()
                .fg(Color::Rgb(4, 18, 13))
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD),
        )
        .style(Style::default().fg(MUTED))
        .divider(Span::raw(""))
        .padding("", "");
    frame.render_widget(tabs, area);
}

fn draw_table(frame: &mut Frame, app: &mut App, area: Rect) {
    let rows = app.current_rows();
    let header = Row::new(vec![
        Cell::from("ends"),
        Cell::from("price"),
        Cell::from("bids"),
        Cell::from("ship"),
        Cell::from("title"),
        Cell::from("specs"),
        Cell::from("flags"),
    ])
    .style(Style::default().fg(MUTED).add_modifier(Modifier::BOLD));

    let table_rows: Vec<Row> = rows
        .iter()
        .map(|row| {
            let countdown = describe_countdown(row.end_epoch_ms, row.fixed_price);
            let color = if countdown.urgent {
                DANGER
            } else if countdown.soon {
                WARN
            } else {
                MUTED
            };
            let is_new = row.first_observed_at == Some(row.observed_at);
            let mut flags = Vec::new();
            if is_new {
                flags.push(Span::styled("NEW ", Style::default().fg(NEW)));
            }
            if row.watched {
                flags.push(Span::styled("★ ", Style::default().fg(WARN)));
            }
            if !row.matches_keyword {
                flags.push(Span::styled("off ", Style::default().fg(MUTED)));
            }
            if row.ignored {
                flags.push(Span::styled("⊘ ", Style::default().fg(DANGER)));
            }
            if row.fixed_price {
                flags.push(Span::styled("BIN ", Style::default().fg(NEW)));
            }
            if !row.specs.description_available {
                flags.push(Span::styled(
                    "t ",
                    Style::default().fg(Color::Rgb(90, 106, 120)),
                ));
            }
            Row::new(vec![
                Cell::from(countdown.text).style(Style::default().fg(color)),
                Cell::from(format_price(row.current_price)),
                Cell::from(
                    row.num_bids
                        .map(|bids| bids.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                ),
                Cell::from(format_price(row.shipping_price)),
                Cell::from(truncate(&row.title, 46)),
                Cell::from(spec_summary(row)),
                Cell::from(Line::from(flags)),
            ])
        })
        .collect();

    let title = app
        .current_profile()
        .map(|p| {
            format!(
                " {} · {} rows{} ",
                p.label,
                rows.len(),
                if app.only_relevant {
                    " (keyword match)"
                } else {
                    " (loose matches included)"
                }
            )
        })
        .unwrap_or_else(|| " items ".to_string());

    let table = Table::new(
        table_rows,
        [
            Constraint::Length(12),
            Constraint::Length(10),
            Constraint::Length(4),
            Constraint::Length(7),
            Constraint::Min(20),
            Constraint::Length(30),
            Constraint::Length(12),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(36, 49, 61)))
            .title(title),
    )
    .row_highlight_style(
        Style::default()
            .bg(Color::Rgb(22, 32, 43))
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▶ ");
    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn draw_watchlist(frame: &mut Frame, app: &mut App, area: Rect) {
    let header = Row::new(vec![
        Cell::from("id"),
        Cell::from("price"),
        Cell::from("Δ"),
        Cell::from("bids"),
        Cell::from("title"),
        Cell::from("notes"),
    ])
    .style(Style::default().fg(MUTED).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .dashboard
        .watchlist
        .iter()
        .map(|row| {
            let delta = row.price_delta.unwrap_or(0.0);
            let delta_style = if delta > 0.005 {
                Style::default().fg(DANGER)
            } else if delta < -0.005 {
                Style::default().fg(NEW)
            } else {
                Style::default().fg(MUTED)
            };
            Row::new(vec![
                Cell::from(row.item_id.to_string()),
                Cell::from(format_price(row.latest_price)),
                Cell::from(format!("{:+.2}", delta)).style(delta_style),
                Cell::from(
                    row.latest_num_bids
                        .map(|bids| bids.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                ),
                Cell::from(truncate(&row.title, 54)),
                Cell::from(row.watch_notes.clone().unwrap_or_default()),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(8),
            Constraint::Length(5),
            Constraint::Min(24),
            Constraint::Length(22),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(36, 49, 61)))
            .title(format!(
                " watchlist · {} items ",
                app.dashboard.watchlist.len()
            )),
    )
    .row_highlight_style(
        Style::default()
            .bg(Color::Rgb(22, 32, 43))
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▶ ");
    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn draw_ignored(frame: &mut Frame, app: &mut App, area: Rect) {
    let header = Row::new(vec![
        Cell::from("id"),
        Cell::from("price"),
        Cell::from("ends"),
        Cell::from("title"),
        Cell::from("reason"),
    ])
    .style(Style::default().fg(MUTED).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .dashboard
        .ignored
        .iter()
        .map(|row| {
            Row::new(vec![
                Cell::from(row.item_id.to_string()),
                Cell::from(format_price(row.current_price)),
                Cell::from(describe_countdown(row.end_epoch_ms, false).text),
                Cell::from(truncate(&row.title, 56)),
                Cell::from(row.reason.clone().unwrap_or_default()),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(11),
            Constraint::Min(24),
            Constraint::Length(24),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(36, 49, 61)))
            .title(format!(
                " ignored · {} items · press i to restore ",
                app.dashboard.ignored.len()
            )),
    )
    .row_highlight_style(
        Style::default()
            .bg(Color::Rgb(22, 32, 43))
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▶ ");
    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn spec_summary(row: &DashboardRow) -> String {
    let mut parts: Vec<String> = Vec::new();
    for chip in row.specs.chips.iter().take(2) {
        parts.push(format!("{} {}", chip.label, chip.value));
    }
    if parts.is_empty() {
        "-".to_string()
    } else {
        truncate(&parts.join(" · "), 29)
    }
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(36, 49, 61)))
        .title(" selected ");

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.on_ignored_tab() {
        let lines = match app
            .table_state
            .selected()
            .and_then(|index| app.dashboard.ignored.get(index))
        {
            Some(row) => vec![
                Line::from(Span::styled(
                    truncate(&row.title, 120),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(vec![
                    Span::styled("id ", Style::default().fg(MUTED)),
                    Span::raw(row.item_id.to_string()),
                    Span::styled("   price ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.current_price)),
                    Span::styled("   bids ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.num_bids
                            .map(|bids| bids.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                    Span::styled("   ends ", Style::default().fg(MUTED)),
                    Span::raw(row.end_time.clone().unwrap_or_else(|| "-".to_string())),
                ]),
                Line::from(vec![
                    Span::styled("reason ", Style::default().fg(MUTED)),
                    Span::raw(row.reason.clone().unwrap_or_else(|| "(none)".to_string())),
                    Span::styled("   ignored ", Style::default().fg(MUTED)),
                    Span::raw(row.created_at.format("%Y-%m-%d %H:%M").to_string()),
                ]),
                Line::from(vec![
                    Span::styled("url ", Style::default().fg(MUTED)),
                    Span::styled(
                        sgw_core::item_url(row.item_id),
                        Style::default().fg(Color::Rgb(110, 168, 254)),
                    ),
                ]),
                Line::from(Span::styled(
                    "press i to stop ignoring this item",
                    Style::default().fg(MUTED),
                )),
            ],
            None => vec![Line::from(Span::styled(
                "nothing ignored yet — press i on an item to hide it",
                Style::default().fg(MUTED),
            ))],
        };
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
        return;
    }

    if app.on_watchlist_tab() {
        let lines = match app
            .table_state
            .selected()
            .and_then(|index| app.dashboard.watchlist.get(index))
        {
            Some(row) => vec![
                Line::from(Span::styled(
                    truncate(&row.title, 120),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(vec![
                    Span::styled("id ", Style::default().fg(MUTED)),
                    Span::raw(row.item_id.to_string()),
                    Span::styled("   price ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.latest_price)),
                    Span::styled(" → ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.first_price)),
                    Span::styled("   bids ", Style::default().fg(MUTED)),
                    Span::raw(format!(
                        "{} → {}",
                        row.first_num_bids.unwrap_or(0),
                        row.latest_num_bids.unwrap_or(0)
                    )),
                ]),
                Line::from(vec![
                    Span::styled("first seen ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.first_observed_at
                            .map(|at| at.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                    Span::styled("   latest ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.latest_observed_at
                            .map(|at| at.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("url ", Style::default().fg(MUTED)),
                    Span::styled(
                        sgw_core::item_url(row.item_id),
                        Style::default().fg(Color::Rgb(110, 168, 254)),
                    ),
                ]),
                Line::from(Span::styled(
                    row.watch_notes.clone().unwrap_or_default(),
                    Style::default().fg(Color::Rgb(216, 196, 138)),
                )),
            ],
            None => vec![Line::from(Span::styled(
                "no watchlisted items — press w on an item to watch it",
                Style::default().fg(MUTED),
            ))],
        };
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
        return;
    }

    let lines = match app.selected_row() {
        Some(row) => {
            let mut lines = vec![
                Line::from(Span::styled(
                    truncate(&row.title, 120),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(vec![
                    Span::styled("id ", Style::default().fg(MUTED)),
                    Span::raw(row.item_id.to_string()),
                    Span::styled("   price ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.current_price)),
                    Span::styled("   min ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.minimum_bid)),
                    Span::styled("   buy now ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.buy_now_price)),
                    Span::styled("   bids ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.num_bids
                            .map(|bids| bids.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                    Span::styled("   ship ", Style::default().fg(MUTED)),
                    Span::raw(format_price(row.shipping_price)),
                ]),
                Line::from(vec![
                    Span::styled("ends ", Style::default().fg(MUTED)),
                    Span::raw(row.end_time.clone().unwrap_or_else(|| "-".to_string())),
                    Span::styled("  (", Style::default().fg(MUTED)),
                    Span::raw(describe_countdown(row.end_epoch_ms, row.fixed_price).text),
                    Span::styled(")   seller ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.seller_id
                            .map(|id| id.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                    Span::styled("   category ", Style::default().fg(MUTED)),
                    Span::raw(row.category_name.clone().unwrap_or_else(|| "-".to_string())),
                ]),
                Line::from(vec![
                    Span::styled("first seen ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.first_observed_at
                            .map(|at| at.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                    Span::styled("   observed ", Style::default().fg(MUTED)),
                    Span::raw(row.observed_at.format("%Y-%m-%d %H:%M").to_string()),
                    Span::styled("   detail ", Style::default().fg(MUTED)),
                    Span::raw(
                        row.latest_detail_fetched_at
                            .map(|at| at.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "not fetched".to_string()),
                    ),
                ]),
            ];
            if !row.specs.chips.is_empty() {
                let mut spans = vec![Span::styled("specs ", Style::default().fg(MUTED))];
                for chip in &row.specs.chips {
                    let style = match chip.label.as_str() {
                        "VRAM" | "RAM" | "Storage" | "Size" => {
                            Style::default().fg(Color::Rgb(143, 227, 196))
                        }
                        "Condition" => Style::default().fg(WARN),
                        _ => Style::default().fg(Color::Rgb(185, 201, 214)),
                    };
                    spans.push(Span::styled(
                        format!("{} {}  ", chip.label, chip.value),
                        style,
                    ));
                }
                lines.push(Line::from(spans));
            } else {
                lines.push(Line::from(Span::styled(
                    "specs none mined yet — press s to sync, then detail sync for descriptions",
                    Style::default().fg(MUTED),
                )));
            }
            let profiles = app
                .detail
                .as_ref()
                .map(|detail| detail.profiles.join(", "))
                .filter(|slugs| !slugs.is_empty())
                .unwrap_or_else(|| "-".to_string());
            lines.push(Line::from(vec![
                Span::styled("listing ", Style::default().fg(MUTED)),
                Span::raw(listing_label(row.listing_type, row.fixed_price)),
                Span::styled("   images ", Style::default().fg(MUTED)),
                Span::raw(row.image_urls.len().to_string()),
                Span::styled("   keywords ", Style::default().fg(MUTED)),
                Span::raw(truncate(&profiles, 34)),
                Span::styled("   url ", Style::default().fg(MUTED)),
                Span::styled(
                    item_url(row.item_id),
                    Style::default().fg(Color::Rgb(110, 168, 254)),
                ),
            ]));
            if let Some(notes) = row.watch_notes {
                lines.push(Line::from(Span::styled(
                    format!("notes {notes}"),
                    Style::default().fg(Color::Rgb(216, 196, 138)),
                )));
            }
            lines
        }
        None => vec![Line::from(Span::styled(
            "no rows for this keyword — press s to sync",
            Style::default().fg(MUTED),
        ))],
    };
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let line = Line::from(vec![
        Span::styled(" tab/h/l", Style::default().fg(MUTED)),
        Span::styled(" switch ", Style::default().fg(Color::Gray)),
        Span::styled("j/k", Style::default().fg(MUTED)),
        Span::styled(" move ", Style::default().fg(Color::Gray)),
        Span::styled("g/G", Style::default().fg(MUTED)),
        Span::styled(" top/end ", Style::default().fg(Color::Gray)),
        Span::styled("w", Style::default().fg(MUTED)),
        Span::styled(" watch ", Style::default().fg(Color::Gray)),
        Span::styled("i", Style::default().fg(MUTED)),
        Span::styled(" ignore ", Style::default().fg(Color::Gray)),
        Span::styled("o", Style::default().fg(MUTED)),
        Span::styled(" show ignored ", Style::default().fg(Color::Gray)),
        Span::styled("s", Style::default().fg(MUTED)),
        Span::styled(" sync ", Style::default().fg(Color::Gray)),
        Span::styled("d", Style::default().fg(MUTED)),
        Span::styled(" detail ", Style::default().fg(Color::Gray)),
        Span::styled("D", Style::default().fg(MUTED)),
        Span::styled(" due ", Style::default().fg(Color::Gray)),
        Span::styled("b", Style::default().fg(MUTED)),
        Span::styled(" bids ", Style::default().fg(Color::Gray)),
        Span::styled("p", Style::default().fg(MUTED)),
        Span::styled(" profiles ", Style::default().fg(Color::Gray)),
        Span::styled("r", Style::default().fg(MUTED)),
        Span::styled(" reload ", Style::default().fg(Color::Gray)),
        Span::styled("f", Style::default().fg(MUTED)),
        Span::styled(" filter ", Style::default().fg(Color::Gray)),
        Span::styled("q", Style::default().fg(MUTED)),
        Span::styled(" quit  ", Style::default().fg(Color::Gray)),
        Span::styled(
            format!("tab {}/{}  ", app.tab + 1, app.tab_count()),
            Style::default().fg(Color::Rgb(90, 106, 120)),
        ),
        Span::styled(
            format!("db {}", app.db),
            Style::default().fg(Color::Rgb(90, 106, 120)),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

struct Countdown {
    text: String,
    urgent: bool,
    soon: bool,
}

fn describe_countdown(end_epoch_ms: Option<i64>, fixed_price: bool) -> Countdown {
    if fixed_price {
        return Countdown {
            text: "buy now".to_string(),
            urgent: false,
            soon: false,
        };
    }
    let Some(end) = end_epoch_ms else {
        return Countdown {
            text: "—".to_string(),
            urgent: false,
            soon: false,
        };
    };
    let remaining = end - Utc::now().timestamp_millis();
    if remaining <= 0 {
        return Countdown {
            text: "ended".to_string(),
            urgent: false,
            soon: false,
        };
    }
    // Under 24h, match the website's "Time Left: 5m 32s" precision.
    let seconds = remaining / 1_000;
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    let text = if days > 0 {
        format!("{}d {}h", days, hours % 24)
    } else if hours > 0 {
        format!("{}h {}m {}s", hours, minutes % 60, seconds % 60)
    } else {
        format!("{}m {}s", minutes, seconds % 60)
    };
    Countdown {
        text,
        urgent: remaining < 3_600_000,
        soon: remaining < 6 * 3_600_000,
    }
}

fn describe_ago(epoch_ms: i64) -> String {
    let diff = Utc::now().timestamp_millis() - epoch_ms;
    if diff < 60_000 {
        return "just now".to_string();
    }
    let minutes = diff / 60_000;
    if minutes < 60 {
        return format!("{minutes}m ago");
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    format!("{}d ago", hours / 24)
}

fn listing_label(listing_type: Option<i64>, fixed_price: bool) -> &'static str {
    match (listing_type, fixed_price) {
        (Some(1), _) => "buy it now (fixed price)",
        (Some(2), _) => "auction + buy now",
        (Some(0), _) => "auction",
        _ => "-",
    }
}

fn format_price(value: Option<f64>) -> String {
    match value {
        Some(value) => format!("${value:.2}"),
        None => "—".to_string(),
    }
}

fn truncate(raw: &str, max: usize) -> String {
    if raw.chars().count() <= max {
        return raw.to_string();
    }
    let mut out: String = raw.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
