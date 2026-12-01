pub const INDEX_HTML: &str = r###"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Mesh Zettelkasten</title>
  <link rel="stylesheet" href="/assets/style.css">
</head>
<body>
  <header class="topbar">
    <a class="brand" href="/">Mesh</a>
    <div class="search-wrap">
      <input id="search" type="search" placeholder="Search title, tag, author, id..." autocomplete="off" />
      <div id="search-status" class="search-status"></div>
      <div id="search-suggest" class="search-suggest hidden"></div>
    </div>
    <nav class="nav">
      <a href="/" data-nav>Notes</a>
      <a href="/?view=tags" data-nav>Tags</a>
      <a href="/?view=authors" data-nav>Authors</a>
    </nav>
  </header>
  <main id="app" class="app">
    <div class="loading">Loading...</div>
  </main>
  <script src="/assets/app.js"></script>
</body>
</html>
"###;

pub const STYLE_CSS: &str = r###" :root {
  /* Everforest light medium palette */
  --bg: #fdf6e3; --bg-dim: #efebd4; --bg1: #f4f0d9; --bg2: #efebd4; --bg3: #e6e2cc; --bg4: #e0dcc7; --bg5: #bdc3af;
  --bg-visual: #eaedc8; --bg-red: #fde3da; --bg-green: #f0f1d2; --bg-blue: #e9f0e9; --bg-yellow: #faedcd; --bg-purple: #fae8e2;
  --fg: #5c6a72; --red: #f85552; --orange: #f57d26; --yellow: #dfa000; --green: #8da101; --aqua: #35a77c; --blue: #3a94c5; --purple: #df69ba;
  --grey0: #a6b0a0; --grey1: #939f91; --grey2: #829181;
  --panel: #fffbef; --ink: var(--fg); --muted: var(--grey2); --line: var(--bg4);
  --accent: var(--blue); --accent-soft: var(--bg-blue); --warn: var(--orange); --shadow: 0 1px 2px rgba(92,106,114,.06);
  --mono: ui-monospace, SFMono-Regular, Menlo, monospace; --sans: "Iowan Old Style", "Palatino", Georgia, serif;
}
* { box-sizing: border-box; }
body { margin: 0; font-family: var(--sans); color: var(--ink); background: linear-gradient(180deg, var(--bg-dim) 0%, var(--bg) 180px); }
a { color: var(--blue); text-decoration: underline; text-decoration-color: rgba(58,148,197,.35); text-underline-offset: 2px; }
a:hover { text-decoration-color: var(--blue); }
.topbar { position: sticky; top: 0; z-index: 10; display: grid; grid-template-columns: auto 1fr auto; gap: 16px; align-items: center; padding: 14px 20px; background: rgba(253,246,227,.94); backdrop-filter: blur(8px); border-bottom: 1px solid var(--line); }
.brand { font-size: 1.3rem; font-weight: 700; letter-spacing: .02em; color: var(--fg); text-decoration: none; }
.nav { display: flex; gap: 14px; font-size: .95rem; }
.nav a { text-decoration: none; }
.search-wrap { position: relative; }
#search { width: 100%; padding: 10px 12px; border: 1px solid var(--bg5); border-radius: 8px; font: inherit; background: var(--panel); color: var(--fg); }
#search:focus { outline: 2px solid var(--bg-blue); border-color: var(--blue); }
.search-status { position: absolute; right: 10px; top: 50%; transform: translateY(-50%); font-size: .75rem; color: var(--muted); }
.search-suggest { position: absolute; top: calc(100% + 4px); left: 0; right: 0; background: var(--panel); border: 1px solid var(--line); border-radius: 10px; box-shadow: 0 8px 24px rgba(92,106,114,.12); max-height: 360px; overflow-y: auto; z-index: 20; }
.search-suggest.hidden { display: none; }
.suggest-item { display: block; padding: 10px 12px; border-bottom: 1px solid var(--bg3); text-decoration: none; color: var(--fg); }
.suggest-item:last-child { border-bottom: none; }
.suggest-item:hover, .suggest-item.active { background: var(--bg1); }
.suggest-title { font-size: .95rem; }
.suggest-meta { font-size: .78rem; color: var(--muted); display: flex; gap: 8px; flex-wrap: wrap; margin-top: 2px; }
.suggest-empty { padding: 10px 12px; color: var(--muted); font-size: .9rem; }
.app { max-width: 1200px; margin: 0 auto; padding: 24px 20px 48px; }
.panel { background: var(--panel); border: 1px solid var(--line); border-radius: 12px; box-shadow: var(--shadow); }
.page-title { margin: 0 0 6px; font-size: 2rem; line-height: 1.15; color: var(--fg); }
.muted { color: var(--muted); }
.meta-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 10px 16px; padding: 16px; margin: 16px 0 20px; }
.meta-item .label { display: block; font-size: .72rem; text-transform: uppercase; letter-spacing: .08em; color: var(--grey1); margin-bottom: 4px; }
.meta-item .value { font-size: .95rem; word-break: break-word; }
.bib-block { padding: 16px; margin: 0 0 20px; }
.bib-raw { margin-top: 10px; }
.bib-raw summary { cursor: pointer; color: var(--grey1); font-size: .85rem; }
.bib-raw pre { margin: 8px 0 0; background: var(--bg1); padding: 12px; overflow: auto; border-radius: 8px; border: 1px solid var(--bg4); }
.bib-raw code { font-family: var(--mono); font-size: .85em; color: var(--fg); }
.pills { display: flex; flex-wrap: wrap; gap: 6px; }
.pill { display: inline-block; padding: 2px 8px; border-radius: 999px; background: var(--bg-blue); color: var(--aqua); font-size: .82rem; border: 1px solid #cfe5d6; text-decoration: none; font-style: italic; }
.pill.type { background: var(--bg-yellow); color: var(--yellow); border-color: #efe0b0; font-style: normal; }
.layout { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 20px; }
.content { padding: 22px 24px; }
.content h1, .content h2, .content h3, .content h4, .content h5, .content h6 { margin-top: 1.4em; line-height: 1.2; padding: 6px 10px; border-radius: 6px; background: var(--bg-dim); }
.content h1:first-child, .content h2:first-child { margin-top: 0; }
.content p, .content li, .content blockquote { line-height: 1.65; }
.content strong, .content b { color: var(--red); font-weight: 700; }
.content em, .content i { color: var(--green); font-style: italic; }
.content strong em, .content em strong, .content b i, .content i b { color: var(--red); font-weight: 700; font-style: italic; }
.content ul, .content ol { padding-left: 1.5em; }
.content li::marker { color: var(--orange); font-weight: 700; }
.content a { color: var(--blue); text-decoration: underline; }
.content code { font-family: var(--mono); font-size: .9em; background: var(--bg1); padding: 1px 4px; border-radius: 4px; color: var(--purple); }
.content pre { background: var(--bg1); padding: 12px; overflow: auto; border-radius: 8px; border: 1px solid var(--bg4); }
.content pre code { background: transparent; padding: 0; color: var(--fg); }
.content blockquote { margin-left: 0; padding-left: 14px; border-left: 3px solid var(--grey1); color: var(--fg); background: var(--bg1); border-radius: 0 6px 6px 0; }
.content table { border-collapse: collapse; width: 100%; }
.content th, .content td { border: 1px solid var(--line); padding: 6px 8px; text-align: left; vertical-align: top; }
.content th { background: var(--bg-dim); }
.content mark { background: var(--bg-green); color: inherit; padding: 0 2px; border-radius: 2px; }
.content mark.agent-addition { background: var(--bg-purple); color: inherit; padding: 0 2px; border-radius: 2px; box-shadow: inset 0 -2px 0 rgba(223,105,186,.35); }
.content hr { border: none; border-top: 1px solid var(--bg4); }
.sidebar { padding: 16px; align-self: start; position: sticky; top: 84px; }
.sidebar h3 { margin: 0 0 10px; font-size: .85rem; text-transform: uppercase; letter-spacing: .08em; color: var(--grey1); }
.sidebar section + section { margin-top: 18px; padding-top: 14px; border-top: 1px solid var(--line); }
.link-list { list-style: none; padding: 0; margin: 0; }
.link-list li { padding: 4px 0; font-size: .92rem; }
.link-group + .link-group { margin-top: 10px; }
.link-group-label { font-size: .75rem; text-transform: uppercase; letter-spacing: .06em; color: var(--grey1); margin-bottom: 2px; }
.list { display: flex; flex-direction: column; gap: 10px; }
.list-item { padding: 14px 16px; }
.list-item h3 { margin: 0 0 4px; font-size: 1.05rem; }
.list-item .meta { font-size: .85rem; color: var(--muted); display: flex; gap: 10px; flex-wrap: wrap; }
.section-head { display: flex; justify-content: space-between; align-items: baseline; gap: 12px; margin: 24px 0 12px; }
.section-head h2 { margin: 0; font-size: 1.1rem; }
.count { color: var(--muted); font-size: .9rem; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 12px; }
.card { padding: 14px 16px; }
.card h3 { margin: 0 0 8px; font-size: 1rem; }
.empty { padding: 24px; color: var(--muted); }
.error { padding: 16px; color: var(--red); background: var(--bg-red); border: 1px solid #f5c2c2; border-radius: 10px; }
.search-results { margin-bottom: 24px; }
@media (max-width: 900px) { .layout { grid-template-columns: 1fr; } .sidebar { position: static; } }
@media (max-width: 700px) { .topbar { grid-template-columns: 1fr; } .nav { justify-content: flex-start; } }
"###;

pub const APP_JS: &str = r###"const state = { index: null, tags: null, authors: null, searchTimer: null };
const $ = (s) => document.querySelector(s);
const app = $('#app');
const searchInput = $('#search');
const searchStatus = $('#search-status');
const suggest = $('#search-suggest');

init();

async function init() {
  searchInput.addEventListener('input', onSearchInput);
  searchInput.addEventListener('keydown', onSearchKey);
  window.addEventListener('popstate', route);
  document.addEventListener('click', (e) => { if (!e.target.closest('.search-wrap')) hideSuggest(); });
  searchInput.addEventListener('focus', () => { if (searchInput.value.trim()) onSearchInput(); });
  await loadIndex();
  route();
}

async function loadIndex() {
  try {
    const [index, tags, authors] = await Promise.all([
      fetch('/api/index').then(r => ok(r)),
      fetch('/api/tags').then(r => ok(r)),
      fetch('/api/authors').then(r => ok(r)),
    ]);
    state.index = index || [];
    state.tags = tags || [];
    state.authors = authors || [];
  } catch (e) {
    app.innerHTML = `<div class="error">Failed to load index: ${esc(e.message)}</div>`;
  }
}

async function ok(r) { if (!r.ok) throw new Error(await r.text()); return r.json(); }
function esc(s) { return String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c])); }
function norm(s) { return String(s || '').toLowerCase(); }
function arr(v) { return Array.isArray(v) ? v : (v ? [v] : []); }
function noteById(id) { return (state.index||[]).find(n => n.id === id); }
function isAncestorInVault(candidate, descendant, seen=new Set()) {
  if (!candidate || !descendant || seen.has(descendant)) return false;
  seen.add(descendant);
  const d = noteById(descendant);
  if (!d) return false;
  const parents = arr(d.source_parents);
  if (parents.includes(candidate)) return true;
  return parents.some(p => isAncestorInVault(candidate, p, seen));
}
function immediateSourceParents(n) {
  const parents = arr(n && n.source_parents).filter(Boolean);
  return parents.filter(p => !parents.some(other => other !== p && isAncestorInVault(p, other)));
}
function sourceDisplayName(n, opts={}) {
  if (!n) return '';
  if (n.type !== 'source') return n.title || n.id;
  const authors = arr(n.authors).filter(Boolean);
  const immed = immediateSourceParents(n);
  const chainParts = [];
  if (immed.length === 1) {
    const primary = noteById(immed[0]);
    if (primary) {
      for (const pid of arr(primary.source_parents)) {
        const p = noteById(pid);
        if (p) chainParts.push(p.title || p.id);
      }
      chainParts.push(primary.title || primary.id);
    } else {
      chainParts.push(immed[0]);
    }
  } else if (immed.length > 1) {
    // Multiple independent origins: avoid a misleading single chain.
    // Show immediate parent titles joined compactly.
    for (const pid of immed) {
      const p = noteById(pid);
      chainParts.push(p ? (p.title || p.id) : pid);
    }
  } else {
    for (const pid of arr(n.source_parents)) {
      const p = noteById(pid);
      if (p) chainParts.push(p.title || p.id);
    }
  }
  const selfTitle = n.title || n.id;
  if (!opts.omitSelf) chainParts.push(selfTitle);
  const chain = chainParts.join(' › ');
  if (!chain) return authors.length ? authors.join(', ') : selfTitle;
  return authors.length ? `${authors.join(', ')}: ${chain}` : chain;
}
function noteLabel(id) {
  const n = noteById(id);
  if (!n) return id;
  return sourceDisplayName(n) || n.title || n.id;
}
function noteLink(id, extraClass='') { const cls = extraClass ? ` class="${extraClass}"` : ''; return `<a${cls} href="/note/${encodeURIComponent(id)}">${esc(noteLabel(id))}</a>`; }
function kindLabel(kind) {
  const k = String(kind || '').toLowerCase();
  if (k === 'intext_link') return 'In-text link';
  if (k === 'frontmatter_reference') return 'Frontmatter reference';
  if (k === 'author') return 'Author';
  if (k === 'parent') return 'Source parent';
  return k ? k.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase()) : 'Link';
}

function hideSuggest() { suggest.classList.add('hidden'); suggest.innerHTML = ''; }
function showSuggest(items, q) {
  if (!q) return hideSuggest();
  if (!items.length) {
    suggest.innerHTML = `<div class="suggest-empty">No title/tag matches</div>`;
  } else {
    suggest.innerHTML = items.slice(0, 12).map(n => {
      const label = sourceDisplayName(n) || n.title || n.id;
      const tags = arr(n.tags).slice(0,4).map(t => `#${esc(t)}`).join(' ');
      const authors = arr(n.authors).slice(0,2).map(a => esc(a)).join(', ');
      return `<a class="suggest-item" href="/note/${encodeURIComponent(n.id)}"><div class="suggest-title">${esc(label)}</div><div class="suggest-meta"><span class="pill type">${esc(n.type||'note')}</span>${authors?`<span>${authors}</span>`:''}${tags?`<span>${tags}</span>`:''}</div></a>`;
    }).join('') + `<div class="suggest-empty">Press Enter for semantic search</div>`;
  }
  suggest.classList.remove('hidden');
}

function onSearchInput() {
  clearTimeout(state.searchTimer);
  const q = searchInput.value.trim();
  searchStatus.textContent = q ? 'filtering' : '';
  if (!q) { hideSuggest(); route(); return; }
  state.searchTimer = setTimeout(() => { showSuggest(searchIndex(q), q); }, 80);
}

async function onSearchKey(e) {
  if (e.key === 'Escape') { hideSuggest(); searchInput.blur(); return; }
  if (e.key !== 'Enter') return;
  const q = searchInput.value.trim();
  if (!q) return;
  e.preventDefault();
  hideSuggest();
  await renderSemanticPage(q);
}

function fuzzyScore(q, text) {
  q = norm(q); text = norm(text);
  if (!q) return 0;
  if (text.includes(q)) return 100 + (q.length / Math.max(text.length, 1)) * 20;
  let qi = 0, score = 0, last = -2;
  for (let i = 0; i < text.length && qi < q.length; i++) {
    if (text[i] === q[qi]) { score += 10 - Math.min(i - last - 1, 5); last = i; qi++; }
  }
  return qi === q.length ? score : 0;
}

function searchIndex(q) {
  const scored = [];
  for (const n of (state.index || [])) {
    const hay = [n.title, n.id, n.type, ...arr(n.tags), ...arr(n.authors)].join(' ');
    const s = fuzzyScore(q, hay) + fuzzyScore(q, n.title) * 2 + fuzzyScore(q, arr(n.tags).join(' '));
    if (s > 0) scored.push({ ...n, _score: s });
  }
  scored.sort((a,b) => b._score - a._score || String(b.modified||'').localeCompare(String(a.modified||'')));
  return scored.slice(0, 80);
}

async function renderSemanticPage(q) {
  searchStatus.textContent = 'semantic...';
  app.innerHTML = `<div class="loading">Searching semantically...</div>`;
  try {
    const res = await fetch('/api/search?q=' + encodeURIComponent(q) + '&limit=30').then(r => ok(r));
    const items = res || [];
    searchStatus.textContent = 'semantic';
    app.innerHTML = `<div class="search-results"><div class="section-head"><h1 class="page-title">Semantic search</h1><div class="count">${esc(q)}</div></div>
      <div class="list">${items.length ? items.map(semanticItem).join('') : `<div class="empty panel">No semantic matches. Embeddings may not be available.</div>`}</div></div>`;
  } catch (err) {
    searchStatus.textContent = 'semantic unavailable';
    app.innerHTML = `<div class="error">Semantic search failed: ${esc(err.message)}</div>`;
  }
}

function noteItem(n) {
  const tags = arr(n.tags).slice(0,8).map(t => `<a class="pill" href="/tag/${encodeURIComponent(t)}">#${esc(t)}</a>`).join('');
  const authors = arr(n.authors).slice(0,4).map(a => `<span class="muted">${esc(a)}</span>`).join(', ');
  const label = sourceDisplayName(n) || n.title || n.id;
  return `<article class="panel list-item"><h3><a href="/note/${encodeURIComponent(n.id)}">${esc(label)}</a></h3>
    <div class="meta"><span class="pill type">${esc(n.type||'note')}</span>${authors?`<span>${authors}</span>`:''}<span>${esc(fmtDate(n.modified))}</span></div>
    <div class="pills" style="margin-top:8px">${tags}</div></article>`;
}

function semanticItem(h) {
  const heading = h.heading ? ` <span class="muted">/ ${esc(h.heading)}</span>` : '';
  const title = noteLabel(h.note_id) || h.title || h.note_id;
  return `<article class="panel list-item"><h3><a href="/note/${encodeURIComponent(h.note_id)}">${esc(title)}</a>${heading}</h3>
    <div class="meta"><span class="pill type">score ${Number(h.score||0).toFixed(3)}</span>${h.line?`<span>line ${esc(h.line)}</span>`:''}</div>
    ${h.snippet?`<div class="muted" style="margin-top:8px">${esc(h.snippet)}</div>`:''}</article>`;
}

function fmtDate(s) { if (!s) return ''; return String(s).replace('T', ' ').replace(/\.\d+$/, '').replace(/Z$/, ''); }

async function route() {
  if (!state.index) return;
  hideSuggest();
  searchStatus.textContent = searchInput.value.trim() ? searchStatus.textContent : '';
  const path = location.pathname;
  const params = new URLSearchParams(location.search);
  if (path.startsWith('/note/')) return renderNote(decodeURIComponent(path.slice('/note/'.length)));
  if (path.startsWith('/tag/')) return renderTag(decodeURIComponent(path.slice('/tag/'.length)));
  if (path.startsWith('/author/')) return renderAuthor(decodeURIComponent(path.slice('/author/'.length)));
  const view = params.get('view');
  if (view === 'tags') return renderTags();
  if (view === 'authors') return renderAuthors();
  return renderHome();
}

function renderHome() {
  const notes = [...state.index].sort((a,b)=>String(b.modified||'').localeCompare(String(a.modified||'')));
  app.innerHTML = `<div class="section-head"><h1 class="page-title">Notes</h1><div class="count">${notes.length} notes</div></div>
    <div class="list">${notes.map(noteItem).join('')}</div>`;
}

function renderTags() {
  const tags = [...state.tags].sort((a,b)=>(b.count||0)-(a.count||0)||String(a.tag).localeCompare(String(b.tag)));
  app.innerHTML = `<div class="section-head"><h1 class="page-title">Tags</h1><div class="count">${tags.length} tags</div></div>
    <div class="grid">${tags.map(t=>`<article class="panel card"><h3><a href="/tag/${encodeURIComponent(t.tag)}">#${esc(t.tag)}</a></h3><div class="muted">${t.count||0} notes</div></article>`).join('')}</div>`;
}

function renderAuthors() {
  const authors = [...state.authors].sort((a,b)=>String(a.title||a.id).localeCompare(String(b.title||b.id)));
  app.innerHTML = `<div class="section-head"><h1 class="page-title">Authors</h1><div class="count">${authors.length} authors</div></div>
    <div class="list">${authors.map(noteItem).join('')}</div>`;
}

function renderTag(tag) {
  const t = (state.tags || []).find(x => x.tag === tag);
  const notes = (t?.notes || []).map(n => state.index.find(i => i.id === n.id) || {id:n.id, title:n.id, type:'note', tags:[], authors:[]});
  app.innerHTML = `<div class="section-head"><h1 class="page-title">#${esc(tag)}</h1><div class="count">${notes.length} notes</div></div>
    <div class="list">${notes.length ? notes.map(noteItem).join('') : `<div class="empty panel">No notes found.</div>`}</div>`;
}

function renderAuthor(id) {
  const notes = (state.index || []).filter(n => arr(n.authors).some(a => a === authorTitle(id) || a === id) || n.id === id);
  const author = state.index.find(n => n.id === id);
  app.innerHTML = `<div class="section-head"><h1 class="page-title">${esc(author?.title || id)}</h1><div class="count">${notes.length} notes</div></div>
    <div class="list">${notes.map(noteItem).join('') || `<div class="empty panel">No notes found.</div>`}</div>`;
}
function authorTitle(id) { return state.index.find(n=>n.id===id)?.title; }

async function renderNote(id) {
  app.innerHTML = `<div class="loading">Loading note...</div>`;
  try {
    const note = await fetch('/api/note/' + encodeURIComponent(id)).then(r => ok(r));
    const meta = note.meta || {};
    const fm = note.frontmatter || {};
    const idxNote = noteById(meta.id || id);
    const displayTitle = idxNote ? (sourceDisplayName(idxNote) || meta.title || id) : (meta.title || id);
    const tags = arr(meta.tags).map(t => `<a class="pill" href="/tag/${encodeURIComponent(t)}">#${esc(t)}</a>`).join('');
    const authorIds = arr(fm.author);
    const authorLinks = authorIds.map(a => noteLink(a, 'pill')).join('');
    const fmRefLinks = (k) => arr(fm[k]).map(v => noteLink(v)).join(', ');
    const metaItems = [];
    const aliases = String(fm.aliases || '').trim();
    if (aliases && aliases !== '[]') metaItems.push(metaItem('Aliases', esc(aliases)));
    metaItems.push(metaItem('Modified', esc(fmtDate(meta.modified))));
    if (tags) metaItems.push(metaItem('Tags', tags));
    if (authorLinks) metaItems.push(metaItem('Authors', `<div class="pills">${authorLinks}</div>`));
    const immed = immediateSourceParents({ source_parents: fm.source_parents });
    if (immed.length === 1) metaItems.push(metaItem('Source parent', noteLink(immed[0])));
    else if (immed.length > 1) metaItems.push(metaItem('Source parents', immed.map(p => noteLink(p)).join(', ')));
    const refs = fmRefLinks('references');
    if (refs) metaItems.push(metaItem('References', refs));
    const bib = note.bibliography;
    const bibHtml = bib && bib.formatted ? `
      <section class="panel bib-block">
        <div class="meta-item"><span class="label">Bibliography</span><div class="value">${esc(bib.formatted).replace(/&lt;i&gt;/g,'<i>').replace(/&lt;\/i&gt;/g,'</i>')}</div></div>
        <details class="bib-raw"><summary>BibTeX</summary><pre><code>${esc(bib.raw || '')}</code></pre></details>
      </section>` : '';
    app.innerHTML = `
      <div class="section-head"><div><h1 class="page-title">${esc(displayTitle)}</h1></div><span class="pill type">${esc(meta.type||'note')}</span></div>
      <section class="panel meta-grid">
        ${metaItems.join('')}
      </section>
      ${bibHtml}
      <div class="layout">
        <article class="panel content">${note.body_html || '<p class="muted">No content.</p>'}</article>
        <aside class="panel sidebar">
          ${linkSection('Anchors', arr(note.anchors).map(a => `<li><a href="#${encodeURIComponent(slug(a.title||a.id||''))}">${esc(a.title||a.id)}</a></li>`))}
          ${groupedLinkSection('Backlinks', arr(note.backlinks).filter(b=>b.direction==='back'))}
          ${groupedLinkSection('Outlinks', arr(note.backlinks).filter(b=>b.direction==='forward'))}
        </aside>
      </div>`;
  } catch (e) {
    app.innerHTML = `<div class="error">Failed to load note: ${esc(e.message)}</div>`;
  }
}

function metaItem(label, value) { return `<div class="meta-item"><span class="label">${esc(label)}</span><div class="value">${value}</div></div>`; }
function linkSection(title, items) { return `<section><h3>${esc(title)}</h3>${items.length?`<ul class="link-list">${items.join('')}</ul>`:`<div class="muted">None</div>`}</section>`; }
function groupedLinkSection(title, items) {
  if (!items.length) return linkSection(title, []);
  const groups = new Map();
  for (const b of items) {
    const k = kindLabel(b.kind);
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(b);
  }
  const html = [...groups.entries()].map(([k, bs]) => {
    const lis = bs.map(b => `<li><a href="/note/${encodeURIComponent(b.id)}">${esc(noteLabel(b.id) || b.title || b.id)}</a></li>`).join('');
    return `<div class="link-group"><div class="link-group-label">${esc(k)}</div><ul class="link-list">${lis}</ul></div>`;
  }).join('');
  return `<section><h3>${esc(title)}</h3>${html}</section>`;
}
function slug(s) { return String(s).toLowerCase().replace(/[^a-z0-9]+/g,'-').replace(/^-+|-+$/g,''); }
"###;
