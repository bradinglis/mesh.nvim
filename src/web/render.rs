use std::collections::BTreeMap;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

use crate::db::{Db, DbValue};
use crate::{Result, MyError};

pub fn note_detail(db: &Db, id: &str, vault_path: Option<&std::path::Path>) -> Result<DbValue> {
    let meta = single_row(
        db,
        &format!(
            "select id, title, modified::varchar as modified, type, path, tags, authors from ({}) where id = ?",
            include_str!("../../sql/notes_details.sql")
        ),
        [id.to_string()],
    )?;

    let Some(meta) = meta else {
        return Err(MyError::String(format!("note '{id}' not found")));
    };

    let frontmatter = frontmatter_table(db, id)?;
    let anchors = db.get_note_anchors(id.to_string())?;
    let backlinks = db.get_backlinks(id.to_string())?;
    let outlinks = db.run_and_return_list(
        r#"
        select refs.kind, refs.to_anchor, refs.line, refs.start_col, refs.end_col,
               notes.note_title as to_title, notes.note_type as to_type
        from refs
        left join notes on notes.note_id = refs.to_anchor
        where refs.note_id = ?
        order by refs.line asc, refs.start_col asc
        "#,
        [id.to_string()],
    )?;

    let body_md = note_markdown(db, id)?;
    let body_html = render_markdown(&body_md, id);
    let bibliography = find_bibliography(vault_path, id);

    Ok(DbValue::Table(vec![
        ("meta".to_string(), meta),
        ("frontmatter".to_string(), frontmatter),
        ("anchors".to_string(), anchors),
        ("backlinks".to_string(), backlinks),
        ("outlinks".to_string(), outlinks),
        ("body_markdown".to_string(), DbValue::String(body_md)),
        ("body_html".to_string(), DbValue::String(body_html)),
        ("bibliography".to_string(), bibliography),
    ]))
}

fn single_row(db: &Db, sql: &str, params: [String; 1]) -> Result<Option<DbValue>> {
    let value = db.run_and_return_list(sql, params)?;
    match value {
        DbValue::List(mut items) => Ok(items.pop()),
        _ => Ok(None),
    }
}

fn frontmatter_table(db: &Db, id: &str) -> Result<DbValue> {
    let fm = db.get_frontmatter(id)?;
    let mut entries = vec![
        ("id".to_string(), DbValue::String(fm.id)),
        ("aliases".to_string(), DbValue::String(fm.aliases)),
        ("type".to_string(), DbValue::String(fm.note_type)),
        ("tags".to_string(), string_list(fm.tags.0)),
    ];
    if let Some(author) = fm.author {
        entries.push(("author".to_string(), string_list(author.0)));
    }
    if let Some(sp) = fm.source_parents {
        entries.push(("source_parents".to_string(), string_list(sp.0)));
    }
    if let Some(refs) = fm.references {
        entries.push(("references".to_string(), string_list(refs.0)));
    }
    Ok(DbValue::Table(entries))
}

fn string_list(items: Vec<String>) -> DbValue {
    DbValue::List(items.into_iter().map(DbValue::String).collect())
}

fn note_markdown(db: &Db, id: &str) -> Result<String> {
    let value = db.run_and_return_list(
        "select line, text from contents where note_id = ? order by line asc",
        [id.to_string()],
    )?;
    let mut max_line = 0usize;
    let mut by_line: BTreeMap<usize, String> = BTreeMap::new();
    if let DbValue::List(rows) = value {
        for row in rows {
            if let DbValue::Table(cols) = row {
                let mut line: Option<usize> = None;
                let mut text: Option<String> = None;
                for (k, v) in cols {
                    match (k.as_str(), v) {
                        ("line", DbValue::Int(n)) if n >= 0 => line = Some(n as usize),
                        ("text", DbValue::String(s)) => text = Some(s),
                        _ => {}
                    }
                }
                if let (Some(l), Some(t)) = (line, text) {
                    if l > max_line { max_line = l; }
                    by_line.insert(l, t);
                }
            }
        }
    }
    let mut out = String::new();
    for l in 1..=max_line {
        if let Some(t) = by_line.get(&l) {
            out.push_str(t);
        }
        out.push('\n');
    }
    Ok(out)
}

pub fn render_markdown(md: &str, current_note_id: &str) -> String {
    let md = rewrite_wikilinks(md, current_note_id);
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(&md, options);
    let events = expand_highlight_events(parser.map(|ev| match ev {
        Event::Html(text) | Event::InlineHtml(text) => Event::Text(text),
        other => other,
    }));
    let mut html_out = String::new();
    html::push_html(&mut html_out, events.into_iter());
    add_heading_ids(&html_out)
}

fn expand_highlight_events<'a>(events: impl Iterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    let mut out = Vec::new();
    let mut in_code = 0usize;
    for ev in events {
        match ev {
            Event::Start(Tag::CodeBlock(_)) => {
                in_code += 1;
                out.push(ev);
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code = in_code.saturating_sub(1);
                out.push(ev);
            }
            Event::Code(_) => out.push(ev),
            Event::Text(text) if in_code == 0 => expand_highlights_in_text(&text, &mut out),
            other => out.push(other),
        }
    }
    out
}

fn expand_highlights_in_text<'a>(text: &str, out: &mut Vec<Event<'a>>) {
    // Handle ==highlight== and ++agent addition++ in plain text events.
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut plain_start = 0;
    while i < bytes.len() {
        let (delim, class) = if i + 1 < bytes.len() && bytes[i] == b'=' && bytes[i + 1] == b'=' {
            ("==", None)
        } else if i + 1 < bytes.len() && bytes[i] == b'+' && bytes[i + 1] == b'+' {
            ("++", Some("agent-addition"))
        } else {
            i += 1;
            continue;
        };
        let d = delim.as_bytes();
        if let Some(end) = find_closing_delim(bytes, i + 2, d) {
            if end > i + 2 {
                if plain_start < i {
                    out.push(Event::Text(text[plain_start..i].to_string().into()));
                }
                let inner = &text[i + 2..end];
                if let Some(cls) = class {
                    out.push(Event::InlineHtml(format!("<mark class=\"{}\">", cls).into()));
                } else {
                    out.push(Event::InlineHtml("<mark>".into()));
                }
                // Recursively handle nested/other highlights inside.
                expand_highlights_in_text(inner, out);
                out.push(Event::InlineHtml("</mark>".into()));
                i = end + 2;
                plain_start = i;
                continue;
            }
        }
        i += 1;
    }
    if plain_start < text.len() {
        out.push(Event::Text(text[plain_start..].to_string().into()));
    }
}

fn find_closing_delim(bytes: &[u8], from: usize, delim: &[u8]) -> Option<usize> {
    let mut i = from;
    while i + 1 < bytes.len() {
        if bytes[i] == delim[0] && bytes[i + 1] == delim[1] {
            return Some(i);
        }
        if bytes[i] == b'\n' {
            return None;
        }
        i += 1;
    }
    None
}

fn add_heading_ids(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 64);
    let mut i = 0;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' && i + 2 < bytes.len() && bytes[i + 1] == b'h' {
            let level = bytes[i + 2];
            if (b'1'..=b'6').contains(&level) {
                // find end of this opening tag
                if let Some(gt) = html[i..].find('>') {
                    let tag = &html[i..i + gt + 1];
                    // skip if already has id
                    if tag.contains(" id=\"") {
                        out.push_str(tag);
                        i += gt + 1;
                        continue;
                    }
                    // capture inner text until closing tag
                    let close = format!("</h{}>", level as char);
                    if let Some(close_pos) = html[i + gt + 1..].find(&close) {
                        let inner = &html[i + gt + 1..i + gt + 1 + close_pos];
                        let text = strip_html_tags(inner);
                        let id = slug_anchor(&text);
                        out.push_str(&format!("<h{} id=\"{}\">", level as char, html_escape_attr(&id)));
                        i += gt + 1;
                        continue;
                    }
                }
            }
        }
        let ch = html[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn html_escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn rewrite_wikilinks(md: &str, current_note_id: &str) -> String {
    let bytes = md.as_bytes();
    let mut i = 0;
    let mut out = String::with_capacity(md.len());
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'[' && bytes[i + 1] == b'[' {
            if let Some(end) = find_close(bytes, i + 2) {
                let inner = &md[i + 2..end];
                out.push_str(&wikilink_to_markdown(inner, current_note_id));
                i = end + 2;
                continue;
            }
        }
        let ch = md[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_close(bytes: &[u8], mut i: usize) -> Option<usize> {
    while i + 1 < bytes.len() {
        if bytes[i] == b']' && bytes[i + 1] == b']' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn wikilink_to_markdown(inner: &str, current_note_id: &str) -> String {
    let (target, alias) = match inner.split_once('|') {
        Some((t, a)) => (t.trim(), Some(a.trim())),
        None => (inner.trim(), None),
    };
    if target.is_empty() {
        return String::new();
    }
    if target.starts_with('#') {
        let anchor = target.trim_start_matches('#');
        let label = alias.unwrap_or(anchor);
        let anchor_id = slug_anchor(anchor);
        return format!("[{}](#user-content-{})", escape_md_label(label), anchor_id);
    }
    let (note, anchor) = match target.split_once('#') {
        Some((n, a)) => (n.trim(), Some(a.trim())),
        None => (target, None),
    };
    let note = if note.is_empty() { current_note_id } else { note };
    let href = if let Some(a) = anchor {
        format!("/note/{}#{}", percent_encode(note), percent_encode(&slug_anchor(a)))
    } else {
        format!("/note/{}", percent_encode(note))
    };
    let label = alias.unwrap_or_else(|| {
        if let Some(a) = anchor { a } else { target }
    });
    format!("[{}]({})", escape_md_label(label), href)
}

fn escape_md_label(s: &str) -> String {
    s.replace('[', "\\[").replace(']', "\\]")
}

fn slug_anchor(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else if c.is_whitespace() || c == '_' { '-' } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn find_bibliography(vault_path: Option<&std::path::Path>, id: &str) -> DbValue {
    let Some(vault) = vault_path else { return DbValue::None; };
    let bib_path = vault.join("sources.bib");
    let Ok(text) = std::fs::read_to_string(&bib_path) else { return DbValue::None; };
    let Some((entry_type, raw)) = extract_bib_entry(&text, id) else { return DbValue::None; };
    let fields = parse_bib_fields(&raw);
    let formatted = format_bib_entry(&entry_type, &fields);
    let mut table = vec![
        ("key".to_string(), DbValue::String(id.to_string())),
        ("entry_type".to_string(), DbValue::String(entry_type)),
        ("raw".to_string(), DbValue::String(raw)),
        ("formatted".to_string(), DbValue::String(formatted)),
    ];
    for (k, v) in fields {
        table.push((format!("field_{k}"), DbValue::String(v)));
    }
    DbValue::Table(table)
}

fn extract_bib_entry(text: &str, key: &str) -> Option<(String, String)> {
    let key_lower = key.to_lowercase();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let at = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() { i += 1; }
            let entry_type = text[at + 1..i].trim().to_lowercase();
            while i < bytes.len() && bytes[i].is_ascii_whitespace() { i += 1; }
            if i < bytes.len() && (bytes[i] == b'{' || bytes[i] == b'(') {
                let open = bytes[i];
                let close = if open == b'{' { b'}' } else { b')' };
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() { i += 1; }
                let key_start = i;
                while i < bytes.len() && bytes[i] != b',' && bytes[i] != close && !bytes[i].is_ascii_whitespace() { i += 1; }
                let found_key = text[key_start..i].trim().to_lowercase();
                // advance to end of this entry by brace balancing
                let mut depth = 1i32;
                let mut j = i;
                let mut end = j;
                let mut in_quote = false;
                while j < bytes.len() {
                    let ch = bytes[j] as char;
                    if ch == '"' { in_quote = !in_quote; }
                    if !in_quote {
                        if bytes[j] == open { depth += 1; }
                        if bytes[j] == close { depth -= 1; if depth == 0 { end = j + 1; break; } }
                    }
                    j += 1;
                    end = j;
                }
                if found_key == key_lower {
                    return Some((entry_type, text[at..end].to_string()));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    None
}

fn parse_bib_fields(raw: &str) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    // crude: split by lines, look for key = {value} or key = "value" or key = number
    for line in raw.lines() {
        let line = line.trim();
        if line.starts_with('@') || line == "}" { continue; }
        let Some((k, v)) = line.split_once('=') else { continue; };
        let k = k.trim().trim_matches(',').to_lowercase();
        if k.is_empty() { continue; }
        let mut v = v.trim().trim_end_matches(',').trim().to_string();
        if (v.starts_with('{') && v.ends_with('}')) || (v.starts_with('"') && v.ends_with('"')) {
            v = v[1..v.len()-1].to_string();
        }
        v = v.replace('{', "").replace('}', "");
        if !v.is_empty() {
            fields.push((k, v));
        }
    }
    fields
}

fn format_bib_entry(entry_type: &str, fields: &[(String, String)]) -> String {
    let get = |name: &str| fields.iter().find(|(k,_)| k == name).map(|(_,v)| v.as_str()).unwrap_or("");
    let author = get("author");
    let editor = get("editor");
    let title = get("title");
    let year = if !get("year").is_empty() { get("year") } else { get("date") };
    let publisher = get("publisher");
    let journal = get("journal");
    let booktitle = get("booktitle");
    let url = get("url");
    let doi = get("doi");
    let mut parts: Vec<String> = Vec::new();
    let who = if !author.is_empty() { author } else { editor };
    if !who.is_empty() { parts.push(who.to_string()); }
    if !year.is_empty() { parts.push(format!("({year})")); }
    if !title.is_empty() { parts.push(format!("\"{title}\"")); }
    if !journal.is_empty() { parts.push(format!("<i>{journal}</i>")); }
    if !booktitle.is_empty() { parts.push(format!("In <i>{booktitle}</i>")); }
    if !publisher.is_empty() { parts.push(publisher.to_string()); }
    if !doi.is_empty() { parts.push(format!("doi:{doi}")); }
    else if !url.is_empty() { parts.push(url.to_string()); }
    if parts.is_empty() { return format!("[{entry_type}]"); }
    parts.join(". ").replace("..", ".")
}
