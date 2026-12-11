//! Self-contained HTML rendering for the local dashboard.
//!
//! The page embeds the `sgw_core::Dashboard` payload as JSON and renders it
//! client-side with inline CSS/JS so the export works offline and the served
//! version needs no asset pipeline.

use sgw_core::Dashboard;

const STYLE: &str = r#"
:root {
  color-scheme: dark;
  --bg: #0b0f14;
  --panel: #111821;
  --panel-2: #16202b;
  --line: #24313d;
  --text: #e6edf3;
  --muted: #8b9aa8;
  --accent: #4fd1a5;
  --accent-2: #6ea8fe;
  --warn: #f0b429;
  --danger: #ff6b6b;
  --new: #7ee787;
}
* { box-sizing: border-box; }
body {
  margin: 0;
  background: radial-gradient(1200px 600px at 15% -10%, #13203000, #0b0f14 60%), var(--bg);
  color: var(--text);
  font: 14px/1.45 ui-sans-serif, -apple-system, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
}
header {
  display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;
  padding: 18px 22px 10px; border-bottom: 1px solid var(--line);
  position: sticky; top: 0; background: rgba(11,15,20,0.92); backdrop-filter: blur(6px); z-index: 5;
}
.brand { font-size: 19px; font-weight: 650; letter-spacing: .3px; }
.brand span { color: var(--muted); font-weight: 400; font-size: 13px; margin-left: 8px; }
.meta { color: var(--muted); font-size: 12px; text-align: right; }
.meta b { color: var(--text); font-weight: 600; }
nav { display: flex; flex-wrap: wrap; gap: 6px; padding: 12px 22px 0; }
nav button {
  background: var(--panel); color: var(--muted); border: 1px solid var(--line);
  padding: 7px 12px; border-radius: 999px; cursor: pointer; font: inherit; font-size: 13px;
  transition: all .12s ease;
}
nav button:hover { color: var(--text); border-color: #33424f; }
nav button.active { color: #04120d; background: var(--accent); border-color: var(--accent); font-weight: 600; }
nav button .n { opacity: .65; margin-left: 6px; font-variant-numeric: tabular-nums; }
.controls {
  display: flex; flex-wrap: wrap; gap: 10px; align-items: center;
  padding: 14px 22px; border-bottom: 1px solid var(--line);
}
input[type=search], select {
  background: var(--panel); color: var(--text); border: 1px solid var(--line);
  border-radius: 8px; padding: 7px 10px; font: inherit; font-size: 13px; min-width: 0;
}
input[type=search] { flex: 1 1 260px; }
input[type=search]:focus, select:focus { outline: 2px solid #2b4d63; outline-offset: 1px; }
label.chk { display: inline-flex; align-items: center; gap: 6px; color: var(--muted); font-size: 13px; cursor: pointer; }
label.chk input { accent-color: var(--accent); }
.count { margin-left: auto; color: var(--muted); font-size: 12px; font-variant-numeric: tabular-nums; }
main {
  display: grid; gap: 14px; padding: 18px 22px 40px;
  grid-template-columns: repeat(auto-fill, minmax(268px, 1fr));
}
.card {
  background: var(--panel); border: 1px solid var(--line); border-radius: 12px; overflow: hidden;
  display: flex; flex-direction: column; position: relative; transition: border-color .12s ease, transform .12s ease;
}
.card:hover { border-color: #3a4d5e; transform: translateY(-1px); }
.thumb { position: relative; aspect-ratio: 16 / 10; background: var(--panel-2); overflow: hidden; }
.thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
.thumb .ph {
  position: absolute; inset: 0; display: grid; place-items: center; color: #4a5a68; font-size: 12px;
}
.badges { position: absolute; top: 8px; left: 8px; display: flex; gap: 6px; }
.badge {
  font-size: 11px; font-weight: 600; padding: 3px 7px; border-radius: 6px;
  background: rgba(6,12,10,.82); color: var(--muted); border: 1px solid #2c3a46;
  font-variant-numeric: tabular-nums;
}
.badge.new { color: #05130c; background: var(--new); border-color: var(--new); }
.badge.soon { color: #1a1205; background: var(--warn); border-color: var(--warn); }
.badge.live { color: #ffe9e9; background: #7a2020; border-color: #a33; }
.badge.gone { color: #9aa; background: #1d2630; }
.star {
  position: absolute; top: 8px; right: 8px; width: 30px; height: 30px; border-radius: 8px;
  display: grid; place-items: center; cursor: pointer; font-size: 15px; line-height: 1;
  background: rgba(6,12,10,.72); border: 1px solid #2c3a46; color: #9fb0be;
}
.star:hover { color: var(--warn); border-color: #4a3c1a; }
.star.on { color: #151005; background: var(--warn); border-color: var(--warn); }
.star.ignore { right: 44px; font-size: 14px; }
.star.ignore:hover { color: #ff9b9b; border-color: #5a2a2a; }
.star.ignore.on { color: #ffe9e9; background: #7a2020; border-color: #a33; }
.card.ignored { opacity: .5; }
.card.ignored:hover { opacity: .85; }
.chip.capacity { color: #8fe3c4; border-color: #245043; font-weight: 600; }
.chip.note { color: #b9c9d6; border-color: #2a3844; }
.chip.cond { color: #f0b429; border-color: #4a3c1a; }
.more { font-size: 11px; color: var(--muted); }
.badge.bin { color: #04120d; background: #7ee787; border-color: #7ee787; font-weight: 700; }
.nav {
  position: absolute; top: 50%; transform: translateY(-50%); width: 30px; height: 44px;
  display: grid; place-items: center; border-radius: 8px; cursor: pointer; user-select: none;
  background: rgba(6,12,10,.72); border: 1px solid #2c3a46; color: #dfe9f1; font-size: 20px; line-height: 1;
  opacity: 0; transition: opacity .12s ease;
}
.card:hover .nav { opacity: 1; }
.nav.prev { left: 6px; }
.nav.next { right: 6px; }
.nav:hover { background: rgba(6,12,10,.92); color: var(--accent); }
.badge.pos { position: absolute; bottom: 8px; right: 8px; font-variant-numeric: tabular-nums; }
.thumb img.zoomable { cursor: zoom-in; }
.toast {
  position: fixed; left: 50%; bottom: 22px; transform: translateX(-50%) translateY(20px);
  background: #16202b; color: var(--text); border: 1px solid #2c3a46; border-radius: 10px;
  padding: 10px 16px; font-size: 13px; opacity: 0; pointer-events: none; transition: all .18s ease;
  z-index: 60; box-shadow: 0 10px 30px rgba(0,0,0,.5);
}
.toast.show { opacity: 1; transform: translateX(-50%) translateY(0); }
.toast.ok { border-color: #2f6b52; }
.toast.warn { border-color: #6b5a2f; }
.toast.err { border-color: #6b2f2f; color: #ffd7d7; }
.lightbox {
  position: fixed; inset: 0; background: rgba(4,7,10,.94); display: none; z-index: 100;
  align-items: center; justify-content: center; flex-direction: column; gap: 10px; padding: 24px;
}
.lightbox.open { display: flex; }
.lightbox img {
  max-width: min(94vw, 1600px); max-height: 80vh; object-fit: contain;
  border-radius: 10px; box-shadow: 0 20px 60px rgba(0,0,0,.7); background: #0b0f14;
}
.lightbox .bar {
  display: flex; align-items: center; gap: 14px; color: var(--muted); font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.lightbox .bar a { color: var(--accent-2); text-decoration: none; }
.lightbox .bar a:hover { text-decoration: underline; }
.lightbox .nav { position: static; transform: none; opacity: 1; width: 42px; height: 42px; font-size: 24px; }
.lightbox .title { color: var(--text); font-size: 14px; max-width: 70vw; text-align: center; }
.lightbox .close {
  position: absolute; top: 18px; right: 22px; width: 40px; height: 40px; border-radius: 10px;
  display: grid; place-items: center; background: rgba(6,12,10,.8); border: 1px solid #2c3a46;
  color: var(--text); font-size: 20px; cursor: pointer;
}
.body { padding: 11px 12px 12px; display: flex; flex-direction: column; gap: 8px; flex: 1; }
.title { font-size: 13.5px; font-weight: 550; line-height: 1.32; margin: 0; }
.title a { color: var(--text); text-decoration: none; }
.title a:hover { color: var(--accent-2); text-decoration: underline; }
.title.clamp { display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
.prices { display: flex; align-items: baseline; gap: 8px; }
.price { font-size: 19px; font-weight: 650; font-variant-numeric: tabular-nums; }
.price small { font-size: 12px; font-weight: 400; color: var(--muted); }
.buynow { font-size: 12px; color: var(--accent); font-variant-numeric: tabular-nums; }
.delta { font-size: 12px; font-variant-numeric: tabular-nums; }
.delta.up { color: var(--danger); }
.delta.down { color: var(--new); }
.delta.flat { color: var(--muted); }
.stats { display: flex; flex-wrap: wrap; gap: 4px 12px; color: var(--muted); font-size: 12px; font-variant-numeric: tabular-nums; }
.stats b { color: #cfe1ee; font-weight: 600; }
.chips { display: flex; flex-wrap: wrap; gap: 5px; }
.chip {
  font-size: 11px; padding: 2px 7px; border-radius: 5px; background: var(--panel-2);
  border: 1px solid var(--line); color: #a9bccb;
}
.chip.cpu { color: #cbb2ff; border-color: #3b2f5a; }
.notes { font-size: 12px; color: #d8c48a; background: #221d0d; border: 1px solid #3a3115; border-radius: 6px; padding: 5px 8px; }
.foot { margin-top: auto; display: flex; justify-content: space-between; gap: 8px; color: var(--muted); font-size: 11.5px; }
.empty { padding: 40px 22px; color: var(--muted); text-align: center; grid-column: 1 / -1; }
footer { padding: 0 22px 30px; color: #5a6a78; font-size: 11.5px; }
kbd { background: var(--panel-2); border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 4px; padding: 1px 5px; font-size: 11px; }
@media (max-width: 620px) { main { grid-template-columns: 1fr; padding: 12px; } header { padding: 14px 12px 8px; } nav, .controls { padding-left: 12px; padding-right: 12px; } }
"#;

const SCRIPT: &str = r#"
const HASH_TABS = ['all', 'watch', 'ignore', ...(DATA.profiles || []).map((p) => p.slug)];
const initialTab = (location.hash || '').replace('#', '');
const state = {
  tab: HASH_TABS.includes(initialTab) ? initialTab : 'all',
  q: '', sort: 'ending', onlyNew: false, onlyWatched: false, onlyRelevant: true,
  showIgnored: false, auctionsOnly: false, data: DATA,
  raw: null,         // last /api/data body, for change detection
  renders: 0,
  galleries: {},     // item_id -> [urls]
  thumb: {},         // item_id -> visible index
  lb: { itemId: null, index: 0 },
};
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const money = (v) => (v === null || v === undefined ? '—' : '$' + Number(v).toFixed(2));

function galleryOf(r) {
  const urls = (r.image_urls && r.image_urls.length) ? r.image_urls : (r.image_url ? [r.image_url] : []);
  return urls.filter(Boolean);
}

let toastTimer = null;
function toast(message, kind = 'ok') {
  const el = $('toast');
  if (!el) return;
  el.textContent = message;
  el.className = 'toast show ' + kind;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.className = 'toast ' + kind; }, 2600);
}

function fmtLocal(ms) {
  if (!ms) return '—';
  const d = new Date(ms);
  return d.toLocaleString([], { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
}

// Matches ShopGoodwill's "Time Left": seconds matter inside the last 24 hours.
function countdown(ms, fixedPrice) {
  if (fixedPrice) return { text: 'buy now', cls: 'gone' };
  if (!ms) return { text: 'no end time', cls: 'gone' };
  const diff = ms - Date.now();
  if (diff <= 0) return { text: 'ended', cls: 'gone' };
  const totalSecs = Math.floor(diff / 1000);
  const d = Math.floor(totalSecs / 86400);
  const h = Math.floor((totalSecs % 86400) / 3600);
  const m = Math.floor((totalSecs % 3600) / 60);
  const s = totalSecs % 60;
  let text;
  if (d > 0) text = `${d}d ${h}h`;
  else if (h > 0) text = `${h}h ${m}m ${s}s`;
  else text = `${m}m ${s}s`;
  const cls = diff < 3600000 ? 'live' : (diff < 6 * 3600000 ? 'soon' : '');
  return { text, cls };
}

// Ignore + relevance toggles define what a keyword tab can show.
function passesFilters(r) {
  if (!state.showIgnored && r.ignored) return false;
  if (state.auctionsOnly && r.fixed_price) return false;
  if (state.onlyRelevant && !r.matches_keyword) return false;
  return true;
}

function tabs() {
  const groups = [['all', 'All', state.data.rows.filter(passesFilters).length]];
  for (const p of state.data.profiles) {
    groups.push([p.slug, p.label, state.data.rows.filter((r) => r.slug === p.slug).filter(passesFilters).length]);
  }
  groups.push(['watch', '★ Watchlist', state.data.watchlist.length]);
  groups.push(['ignore', '⊘ Ignored', (state.data.ignored || []).length]);
  $('tabs').innerHTML = groups.map(([slug, label, n]) =>
    `<button data-tab="${esc(slug)}" class="${state.tab === slug ? 'active' : ''}">${esc(label)}<span class="n">${n}</span></button>`
  ).join('');
  for (const btn of document.querySelectorAll('nav button')) {
    btn.onclick = () => {
      state.tab = btn.dataset.tab;
      if (state.tab !== 'all') location.hash = state.tab; else history.replaceState(null, '', location.pathname);
      render();
    };
  }
}

function visibleRows() {
  let rows = state.data.rows;
  if (state.tab !== 'all' && state.tab !== 'watch') rows = rows.filter((r) => r.slug === state.tab);
  const q = state.q.trim().toLowerCase();
  if (q) {
    rows = rows.filter((r) =>
      [r.title, r.category_name, r.slug, r.cpu_model, r.os, r.form_factor, r.watch_notes]
        .filter(Boolean).join(' ').toLowerCase().includes(q));
  }
  rows = rows.filter(passesFilters);
  if (state.onlyNew) rows = rows.filter((r) => r.first_observed_at === r.observed_at);
  if (state.onlyWatched) rows = rows.filter((r) => r.watched);
  const cmp = {
    ending: (a, b) => (a.end_epoch_ms ?? Infinity) - (b.end_epoch_ms ?? Infinity),
    newest: (a, b) => new Date(b.observed_at) - new Date(a.observed_at),
    price_asc: (a, b) => (a.current_price ?? Infinity) - (b.current_price ?? Infinity),
    price_desc: (a, b) => (b.current_price ?? -Infinity) - (a.current_price ?? -Infinity),
    bids: (a, b) => (b.num_bids ?? -1) - (a.num_bids ?? -1),
    changed: (a, b) => Math.abs((b.current_price ?? 0) - (b.previous_price ?? b.current_price ?? 0)) - Math.abs((a.current_price ?? 0) - (a.previous_price ?? a.current_price ?? 0)),
  }[state.sort] || ((a, b) => 0);
  return [...rows].sort(cmp);
}

const CHIP_CLASS = { VRAM: 'capacity', RAM: 'capacity', Storage: 'capacity', Size: 'capacity', Condition: 'cond', CPU: 'cpu' };
const CHIP_LIMIT = 8;

function specsChips(r) {
  const chips = (r.specs && r.specs.chips) || [];
  if (!chips.length) return '';
  const shown = chips.slice(0, CHIP_LIMIT);
  const hidden = chips.slice(CHIP_LIMIT);
  const html = shown.map((c) =>
    `<span class="chip ${CHIP_CLASS[c.label] || (c.label === 'VRAM' ? 'capacity' : 'note')}">${esc(c.label)} ${esc(c.value)}</span>`
  ).join('');
  const more = hidden.length
    ? `<span class="chip more" title="${esc(hidden.map((c) => c.label + ' ' + c.value).join(' · '))}">+${hidden.length}</span>`
    : '';
  return `<div class="chips">${html}${more}</div>`;
}

function deltaBlock(r) {
  if (r.previous_price === null || r.previous_price === undefined || r.current_price === null) return '';
  const d = Number(r.current_price) - Number(r.previous_price);
  if (Math.abs(d) < 0.005) return '<span class="delta flat">price unchanged</span>';
  const cls = d > 0 ? 'up' : 'down';
  const arrow = d > 0 ? '▲' : '▼';
  return `<span class="delta ${cls}">${arrow} ${money(Math.abs(d)).slice(1)} vs last run</span>`;
}

function card(r) {
  const cd = countdown(r.end_epoch_ms, r.fixed_price);
  const isNew = r.first_observed_at === r.observed_at;
  const images = galleryOf(r);
  const index = Math.min(state.thumb[r.item_id] || 0, Math.max(images.length - 1, 0));
  const current = images[index];
  const img = current
    ? `<img class="zoomable" src="${esc(current)}" loading="lazy" alt="" data-open="${r.item_id}" data-index="${index}" onerror="this.style.display='none';this.nextElementSibling.style.display='grid'"><div class="ph" style="display:none">no image</div>`
    : '<div class="ph">no image</div>';
  const navButtons = images.length > 1
    ? `<button class="nav prev" data-step="-1" data-id="${r.item_id}" title="previous image (${images.length} total)">‹</button>
       <button class="nav next" data-step="1" data-id="${r.item_id}" title="next image">›</button>
       <span class="badge pos" data-count="${r.item_id}">${index + 1}/${images.length}</span>`
    : '';
  const watchBtn = INTERACTIVE
    ? `<button class="star ${r.watched ? 'on' : ''}" data-item="${r.item_id}" data-watched="${r.watched}" title="${r.watched ? 'remove from watchlist' : 'add to watchlist'}">★</button>`
    : (r.watched ? '<div class="star on" title="watchlisted">★</div>' : '');
  const ignoreBtn = INTERACTIVE
    ? `<button class="star ignore ${r.ignored ? 'on' : ''}" data-ignore="${r.item_id}" data-ignored="${r.ignored}" title="${r.ignored ? 'stop ignoring this item' : 'ignore this item'}">⊘</button>`
    : (r.ignored ? '<div class="star ignore on" title="ignored">⊘</div>' : '');
  return `<article class="card ${r.ignored ? 'ignored' : ''}">
    <div class="thumb" data-thumb="${r.item_id}">${img}
      <div class="badges">
        ${isNew ? '<span class="badge new">NEW</span>' : ''}
        ${r.fixed_price ? '<span class="badge bin">BUY NOW</span>' : ''}
        ${r.matches_keyword ? '' : '<span class="badge gone">off-keyword</span>'}
        ${r.ignored ? '<span class="badge gone">ignored</span>' : ''}
        ${r.fixed_price ? '' : `<span class="badge ${cd.cls}" data-end="${r.end_epoch_ms || ''}">${esc(cd.text)}</span>`}
      </div>
      ${navButtons}
      ${ignoreBtn}
      ${watchBtn}
    </div>
    <div class="body">
      <p class="title clamp"><a href="${esc(r.item_url)}" target="_blank" rel="noreferrer">${esc(r.title)}</a></p>
      <div class="prices">
        <span class="price">${money(r.current_price)}</span>
        ${r.buy_now_price ? `<span class="buynow">buy now ${money(r.buy_now_price)}</span>` : (r.minimum_bid ? `<small style="color:var(--muted)">min ${money(r.minimum_bid)}</small>` : '')}
      </div>
      ${deltaBlock(r)}
      <div class="stats">
        <span><b>${r.num_bids ?? 0}</b> bids</span>
        <span>ship <b>${money(r.shipping_price)}</b></span>
        ${r.seller_id ? `<span>seller <b>${r.seller_id}</b></span>` : ''}
        <span>#${r.item_id}</span>
      </div>
      ${specsChips(r)}
      ${r.watch_notes ? `<div class="notes">${esc(r.watch_notes)}</div>` : ''}
      <div class="foot">
        <span>${esc(r.category_name || r.slug)}</span>
        <span>${r.fixed_price ? 'fixed price' : 'ends ' + esc(fmtLocal(r.end_epoch_ms))}</span>
      </div>
    </div>
  </article>`;
}

function renderMeta() {
  const d = state.data;
  const watched = new Set(d.rows.filter((r) => r.watched).map((r) => r.item_id)).size;
  const seen = new Set(d.rows.map((r) => r.item_id)).size;
  const lastRun = d.profiles.map((p) => p.latest_run_at).filter(Boolean).sort().pop();
  $('meta').innerHTML = `<b>${seen}</b> unique items · <b>${d.profiles.length}</b> keywords · <b>${watched}</b> watched<br>
    last sync ${lastRun ? esc(new Date(lastRun).toLocaleString()) : 'never'} · generated ${esc(new Date(d.generated_at).toLocaleString())}`;
  $('generated').textContent = `generated ${new Date(d.generated_at).toLocaleString()}`;
}

function renderWatchlist() {
  const rows = state.data.watchlist;
  if (!rows.length) { $('watch').style.display = 'none'; return; }
  $('watch').style.display = '';
  $('watchItems').innerHTML = rows.map((r) => {
    const d = (r.price_delta ?? 0);
    const cls = d > 0 ? 'up' : (d < 0 ? 'down' : 'flat');
    return `<div class="chip" style="font-size:12px;padding:6px 9px">
      <a href="https://shopgoodwill.com/item/${r.item_id}" target="_blank" rel="noreferrer" style="color:var(--text);text-decoration:none">#${r.item_id}</a>
      ${esc((r.title || '').slice(0, 60))} · ${money(r.latest_price)} · <span class="delta ${cls}">${d > 0 ? '+' : ''}${money(d)}</span>
      ${r.watch_notes ? ` · <span style="color:#d8c48a">${esc(r.watch_notes)}</span>` : ''}
    </div>`;
  }).join('');
}

function render() {
  const filter = $('q');
  const hadFocus = document.activeElement === filter;
  const caret = hadFocus ? [filter.selectionStart, filter.selectionEnd] : null;
  tabs();
  renderMeta();
  renderWatchlist();
  if (state.tab === 'ignore') {
    const rows = state.data.ignored || [];
    $('grid').innerHTML = rows.length
      ? rows.map((r) => `<article class="card ignored">
          <div class="thumb"><div class="ph">ignored</div>
            <div class="badges"><span class="badge gone">ignored</span></div>
            ${INTERACTIVE ? `<button class="star ignore on" data-ignore="${r.item_id}" data-ignored="true" title="stop ignoring">⊘</button>` : ''}
          </div>
          <div class="body">
            <p class="title clamp"><a href="https://shopgoodwill.com/item/${r.item_id}" target="_blank" rel="noreferrer">${esc(r.title || ('#' + r.item_id))}</a></p>
            <div class="prices"><span class="price">${money(r.current_price)}</span></div>
            <div class="stats"><span>#${r.item_id}</span>${r.reason ? `<span>reason <b>${esc(r.reason)}</b></span>` : ''}</div>
            <div class="foot"><span>ignored ${esc(new Date(r.created_at).toLocaleDateString())}</span><span>${esc(fmtLocal(r.end_epoch_ms))}</span></div>
          </div>
        </article>`).join('')
      : '<div class="empty">Nothing ignored. Use the ⊘ button on any card to hide items you never want to see again.</div>';
    $('count').textContent = `${rows.length} ignored`;
    if (INTERACTIVE) wireWatchButtons();
    wireGallery();
    return;
  }
  if (state.tab === 'watch') {
    const rows = state.data.watchlist;
    $('grid').innerHTML = rows.length
      ? rows.map((r) => card({
          slug: 'watch', run_id: 0, item_id: r.item_id, title: r.title, item_url: `https://shopgoodwill.com/item/${r.item_id}`,
          image_url: null, current_price: r.latest_price, minimum_bid: null, buy_now_price: null,
          num_bids: r.latest_num_bids, shipping_price: null, category_name: 'watchlist',
          end_time: null, end_epoch_ms: null, observed_at: r.latest_observed_at, first_observed_at: r.first_observed_at,
          previous_price: r.first_price, previous_num_bids: r.first_num_bids, watched: true, watch_notes: r.watch_notes,
          latest_detail_fetched_at: r.latest_detail_fetched_at, cpu_model: r.cpu_model, ram_gb: r.ram_gb,
          storage_gb: r.storage_gb, storage_kind: r.storage_kind, os: r.os, form_factor: r.form_factor,
        })).join('')
      : '<div class="empty">No watchlisted items yet. Click the ★ on any card to track one.</div>';
    $('count').textContent = `${rows.length} watched`;
    if (INTERACTIVE) wireWatchButtons();
    wireGallery();
    return;
  }
  const rows = visibleRows();
  state.galleries = {};
  for (const row of state.data.rows) state.galleries[row.item_id] = galleryOf(row);
  const pool = state.tab === 'all' ? state.data.rows : state.data.rows.filter((r) => r.slug === state.tab);
  const hidden = pool.length - pool.filter(passesFilters).length;
  $('count').textContent = `${rows.length} shown${hidden > 0 ? ` · ${hidden} filtered out` : ''}`;
  const dayMs = 86400000;
  state.urgent = rows.filter((r) => r.end_epoch_ms && !r.fixed_price && r.end_epoch_ms - Date.now() < dayMs).length;
  $('grid').innerHTML = rows.length
    ? rows.map(card).join('')
    : '<div class="empty">Nothing matches this view yet. Run a sync to collect items.</div>';
  if (INTERACTIVE) wireWatchButtons();
  wireGallery();
  state.renders = (state.renders || 0) + 1;
  document.body.dataset.renders = state.renders;
  if (hadFocus) {
    // A refresh re-renders the grid; keep the user's typing/caret where it was.
    filter.focus();
    if (caret) {
      try { filter.setSelectionRange(caret[0], caret[1]); } catch (_) {}
    }
  }
}

async function postAction(path, itemId, action) {
  const res = await fetch(`${path}?item_id=${itemId}&action=${action}`, { method: 'POST' });
  if (!res.ok) {
    let detail = `HTTP ${res.status}`;
    try { detail = (await res.json()).error || detail; } catch (_) {}
    throw new Error(detail);
  }
  return res.json().catch(() => ({}));
}

function wireIgnoreButtons() {
  for (const btn of document.querySelectorAll('.star[data-ignore]')) {
    btn.onclick = async (ev) => {
      ev.preventDefault();
      ev.stopPropagation();
      const itemId = btn.dataset.ignore;
      const wasIgnored = btn.dataset.ignored === 'true';
      // Optimistic: flip immediately so the click always gives feedback.
      btn.dataset.ignored = String(!wasIgnored);
      btn.classList.toggle('on', !wasIgnored);
      btn.title = wasIgnored ? 'ignore this item' : 'stop ignoring this item';
      const cardEl = btn.closest('.card');
      if (cardEl) cardEl.classList.toggle('ignored', !wasIgnored);
      btn.disabled = true;
      try {
        await postAction('/api/ignore', itemId, wasIgnored ? 'remove' : 'add');
        toast(wasIgnored
          ? `#${itemId} restored — no longer ignored`
          : `#${itemId} ignored — hidden from keyword tabs, undo in the Ignored tab`,
          wasIgnored ? 'ok' : 'warn');
        if (!wasIgnored && !state.showIgnored) {
          setTimeout(() => { refresh(); }, 900);
        } else {
          refresh();
        }
      } catch (err) {
        btn.dataset.ignored = String(wasIgnored);
        btn.classList.toggle('on', wasIgnored);
        if (cardEl) cardEl.classList.toggle('ignored', wasIgnored);
        toast(`Could not update ignore for #${itemId}: ${err.message}`, 'err');
      } finally {
        btn.disabled = false;
      }
    };
  }
}

function wireWatchButtons() {
  wireIgnoreButtons();
  for (const btn of document.querySelectorAll('.star[data-item]')) {
    btn.onclick = async (ev) => {
      ev.preventDefault();
      ev.stopPropagation();
      const itemId = btn.dataset.item;
      const wasWatched = btn.dataset.watched === 'true';
      btn.dataset.watched = String(!wasWatched);
      btn.classList.toggle('on', !wasWatched);
      btn.title = wasWatched ? 'add to watchlist' : 'remove from watchlist';
      btn.disabled = true;
      try {
        await postAction('/api/watch', itemId, wasWatched ? 'remove' : 'add');
        toast(wasWatched ? `#${itemId} removed from watchlist` : `#${itemId} watching — see the Watchlist tab`, 'ok');
        refresh();
      } catch (err) {
        btn.dataset.watched = String(wasWatched);
        btn.classList.toggle('on', wasWatched);
        toast(`Could not update watch for #${itemId}: ${err.message}`, 'err');
      } finally {
        btn.disabled = false;
      }
    };
  }
}

// In-card gallery paging: update the DOM in place, no re-render.
function wireGallery() {
  for (const img of document.querySelectorAll('img[data-open]')) {
    img.onclick = (ev) => {
      ev.stopPropagation();
      openLightbox(Number(img.dataset.open), Number(img.dataset.index) || 0);
    };
  }
  for (const btn of document.querySelectorAll('.nav[data-step]')) {
    btn.onclick = (ev) => {
      ev.preventDefault();
      ev.stopPropagation();
      stepThumb(Number(btn.dataset.id), Number(btn.dataset.step));
    };
  }
}

function stepThumb(itemId, delta) {
  const images = state.galleries[itemId] || [];
  if (images.length < 2) return;
  const current = state.thumb[itemId] || 0;
  const next = (current + delta + images.length) % images.length;
  state.thumb[itemId] = next;
  const thumb = document.querySelector(`[data-thumb="${itemId}"]`);
  if (!thumb) return;
  const img = thumb.querySelector('img.zoomable');
  if (img) { img.src = images[next]; img.style.display = ''; img.dataset.index = String(next); }
  const counter = thumb.querySelector('[data-count]');
  if (counter) counter.textContent = `${next + 1}/${images.length}`;
}

function openLightbox(itemId, index) {
  const images = state.galleries[itemId] || [];
  if (!images.length) return;
  state.lb = { itemId, index: Math.min(index, images.length - 1) };
  $('lightbox').classList.add('open');
  paintLightbox();
}

function paintLightbox() {
  const { itemId, index } = state.lb;
  const images = state.galleries[itemId] || [];
  if (!images.length) return closeLightbox();
  $('lbImg').src = images[index];
  $('lbCounter').textContent = `${index + 1} / ${images.length}`;
  $('lbPrev').style.visibility = images.length > 1 ? 'visible' : 'hidden';
  $('lbNext').style.visibility = images.length > 1 ? 'visible' : 'hidden';
  $('lbLink').href = `https://shopgoodwill.com/item/${itemId}`;
  const row = state.data.rows.find((r) => r.item_id === itemId);
  $('lbTitle').textContent = row ? row.title : `#${itemId}`;
}

function stepLightbox(delta) {
  const images = state.galleries[state.lb.itemId] || [];
  if (images.length < 2) return;
  state.lb.index = (state.lb.index + delta + images.length) % images.length;
  paintLightbox();
}

function closeLightbox() {
  $('lightbox').classList.remove('open');
  state.lb = { itemId: null, index: 0 };
}

async function refresh() {
  if (refreshInFlight) return;
  refreshInFlight = true;
  try {
    const res = await fetch('/api/data', { cache: 'no-store' });
    if (!res.ok) return;
    const text = await res.text();
    if (text === state.raw) return;   // nothing changed: leave the DOM (and images) alone
    state.raw = text;
    state.data = JSON.parse(text);
    render();
  } finally {
    refreshInFlight = false;
  }
}

// Single self-scheduling loop. Installing an interval per render used to stack
// timers until the page thrashed and clicks stopped registering.
const REFRESH_MS = 60000;
let refreshTimer = null;
let refreshInFlight = false;

async function autoRefreshTick() {
  try {
    const modalOpen = $('lightbox').classList.contains('open');
    if (AUTO_REFRESH && !document.hidden && !refreshInFlight && !modalOpen) {
      await refresh();
    }
  } catch (_) {
    // network hiccup: keep the schedule alive rather than dying silently
  } finally {
    refreshTimer = setTimeout(autoRefreshTick, REFRESH_MS);
  }
}

function startAutoRefresh() {
  if (AUTO_REFRESH && !refreshTimer) refreshTimer = setTimeout(autoRefreshTick, REFRESH_MS);
}

document.addEventListener('visibilitychange', () => {
  if (!document.hidden && AUTO_REFRESH) {
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(autoRefreshTick, 500);
  }
});

function tickCountdowns() {
  if (document.hidden) return;
  // Only sub-24h countdowns change every second; skip the DOM work otherwise.
  if (!state.urgent) return;
  for (const badge of document.querySelectorAll('.badge[data-end]')) {
    const end = badge.dataset.end;
    if (!end) continue;
    const cd = countdown(Number(end));
    if (badge.textContent !== cd.text) badge.textContent = cd.text;
    const cls = 'badge ' + cd.cls;
    if (badge.className !== cls) badge.className = cls;
  }
}

$('lbPrev').onclick = (ev) => { ev.stopPropagation(); stepLightbox(-1); };
$('lbNext').onclick = (ev) => { ev.stopPropagation(); stepLightbox(1); };
$('lbClose').onclick = closeLightbox;
$('lightbox').onclick = (ev) => { if (ev.target.id === 'lightbox' || ev.target.id === 'lbImg') closeLightbox(); };

$('q').addEventListener('input', (e) => { state.q = e.target.value; render(); });
$('sort').addEventListener('change', (e) => { state.sort = e.target.value; render(); });
$('onlyNew').addEventListener('change', (e) => { state.onlyNew = e.target.checked; render(); });
$('onlyWatched').addEventListener('change', (e) => { state.onlyWatched = e.target.checked; render(); });
$('showIgnored').addEventListener('change', (e) => { state.showIgnored = e.target.checked; render(); });
$('auctionsOnly').addEventListener('change', (e) => { state.auctionsOnly = e.target.checked; render(); });
document.addEventListener('keydown', (e) => {
  const open = $('lightbox').classList.contains('open');
  if (e.key === 'Escape') {
    if (open) return closeLightbox();
    $('q').value = ''; state.q = ''; render();
    return;
  }
  if (open) {
    if (e.key === 'ArrowLeft') { e.preventDefault(); stepLightbox(-1); }
    if (e.key === 'ArrowRight') { e.preventDefault(); stepLightbox(1); }
    return;
  }
  if (e.key === '/' && document.activeElement !== $('q')) { e.preventDefault(); $('q').focus(); }
});
state.raw = JSON.stringify(state.data);
render();
startAutoRefresh();
// Deep link straight into a gallery: /?image=<item_id>
const deepParams = new URLSearchParams(location.search);
const deepImage = Number(deepParams.get('image'));
if (deepImage) {
  const row = state.data.rows.find((r) => r.item_id === deepImage);
  if (row) {
    state.tab = 'all';
    render();
    openLightbox(deepImage, Math.max(0, Number(deepParams.get('i')) || 0));
  }
}
setInterval(tickCountdowns, 1000);
"#;

/// Render the dashboard as a single self-contained HTML document.
///
/// `interactive` enables watchlist mutations, which only work when the page is
/// served by the local `sgw serve` server.
pub fn render_dashboard_html(dashboard: &Dashboard, interactive: bool) -> String {
    let payload = serde_json::to_string(dashboard).unwrap_or_else(|_| "{}".to_string());
    let payload = payload.replace("</", "<\\/");
    let interactive = if interactive { "true" } else { "false" };
    let auto_refresh = interactive;

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>sgw · goodwill hunting</title>
<style>{style}</style>
</head>
<body>
<header>
  <div class="brand">sgw<span>goodwill hunting</span></div>
  <div class="meta" id="meta"></div>
</header>
<nav id="tabs"></nav>
<div class="controls">
  <input id="q" type="search" placeholder="filter title, category, specs, notes…  ( / )" autocomplete="off">
  <select id="sort" title="sort order">
    <option value="ending">ending soonest</option>
    <option value="changed">biggest price move</option>
    <option value="bids">most bids</option>
    <option value="price_asc">price ↑</option>
    <option value="price_desc">price ↓</option>
    <option value="newest">newest observed</option>
  </select>
  <label class="chk"><input type="checkbox" id="onlyRelevant" checked> keyword match</label>
  <label class="chk"><input type="checkbox" id="onlyNew"> new this run</label>
  <label class="chk"><input type="checkbox" id="onlyWatched"> watched</label>
  <label class="chk"><input type="checkbox" id="showIgnored"> ignored</label>
  <label class="chk"><input type="checkbox" id="auctionsOnly"> auctions only</label>
  <span class="count" id="count"></span>
</div>
<main id="grid"></main>
<section id="watch" style="padding: 0 22px 12px; display:none">
  <h2 style="font-size:13px; color:var(--muted); text-transform:uppercase; letter-spacing:.08em; margin:0 0 8px">Watchlist</h2>
  <div id="watchItems" style="display:flex; flex-wrap:wrap; gap:6px"></div>
</section>
<footer id="generated"></footer>
<div id="lightbox" class="lightbox">
  <div class="close" id="lbClose" title="close (esc)">✕</div>
  <div class="title" id="lbTitle"></div>
  <img id="lbImg" alt="">
  <div class="bar">
    <button class="nav prev" id="lbPrev" title="previous (←)">‹</button>
    <span id="lbCounter">1 / 1</span>
    <button class="nav next" id="lbNext" title="next (→)">›</button>
    <a id="lbLink" target="_blank" rel="noreferrer" href="https://shopgoodwill.com/item/">open listing ↗</a>
  </div>
</div>
<div id="toast" class="toast"></div>
<noscript><p style="padding:22px;color:#f0b429">This dashboard renders from embedded JSON and needs JavaScript enabled.</p></noscript>
<script>
const DATA = {payload};
const INTERACTIVE = {interactive};
const AUTO_REFRESH = {auto_refresh};
{script}
</script>
</body>
</html>
"#,
        style = STYLE,
        payload = payload,
        interactive = interactive,
        auto_refresh = auto_refresh,
        script = SCRIPT,
    )
}
