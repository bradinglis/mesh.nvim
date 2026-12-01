//! Web frontend for serving a mesh zettelkasten.
//!
//! `mesh serve` starts a small synchronous HTTP server that reads from the
//! vault's DuckDB index. Static assets are embedded in the binary; JSON
//! endpoints expose the data the browser uses for index/search/note views.

mod assets;
mod render;

use std::collections::BTreeMap;
use std::path::Path;

use tiny_http::{Header, Method, Request, Response, StatusCode};

use crate::db::{Db, DbValue};
use crate::{MyError, Result, api, semantic_search};

#[derive(Debug, Clone)]
pub struct ServeConfig {
    pub db_path: String,
    pub vault_path: Option<String>,
    pub bind: String,
    pub quiet: bool,
}

pub fn serve(config: ServeConfig) -> Result<()> {
    let server = tiny_http::Server::http(&config.bind)
        .map_err(|e| MyError::String(format!("failed to bind {}: {e}", config.bind)))?;
    if !config.quiet {
        eprintln!("mesh serve: http://{}", config.bind);
        eprintln!("database: {}", config.db_path);
    }

    for request in server.incoming_requests() {
        if let Err(error) = handle_request(request, &config) {
            eprintln!("mesh serve: {error}");
        }
    }
    Ok(())
}

fn handle_request(request: Request, config: &ServeConfig) -> Result<()> {
    let url = request.url().to_string();
    let (path, query) = split_url(&url);
    let method = request.method().clone();

    if method != Method::Get {
        return respond(
            request,
            405,
            "text/plain; charset=utf-8",
            b"Method Not Allowed".to_vec(),
        );
    }

    let result = match path.as_str() {
        "/api/index" => api_index(config),
        "/api/tags" => api_tags(config),
        "/api/authors" => api_authors(config),
        "/api/search" => api_search(config, &query),
        _ if path.starts_with("/api/note/") => {
            let id = path.trim_start_matches("/api/note/");
            api_note(config, &decode_component(id))
        }
        "/assets/app.js" => Ok(binary_response(
            200,
            "application/javascript; charset=utf-8",
            assets::APP_JS.as_bytes().to_vec(),
        )),
        "/assets/style.css" => Ok(binary_response(
            200,
            "text/css; charset=utf-8",
            assets::STYLE_CSS.as_bytes().to_vec(),
        )),
        "/" | "/index.html" => Ok(html_shell()),
        _ if path.starts_with("/note/")
            || path.starts_with("/tag/")
            || path.starts_with("/author/") =>
        {
            Ok(html_shell())
        }
        _ => Ok(binary_response(
            404,
            "text/plain; charset=utf-8",
            b"Not Found".to_vec(),
        )),
    };

    match result {
        Ok(resp) => {
            request
                .respond(resp)
                .map_err(|e| MyError::String(e.to_string()))?;
        }
        Err(error) => {
            let body = json_error(&error.to_string());
            let resp = binary_response(500, "application/json; charset=utf-8", body.into_bytes());
            request
                .respond(resp)
                .map_err(|e| MyError::String(e.to_string()))?;
        }
    }
    Ok(())
}

fn html_shell() -> Response<std::io::Cursor<Vec<u8>>> {
    binary_response(
        200,
        "text/html; charset=utf-8",
        assets::INDEX_HTML.as_bytes().to_vec(),
    )
}

fn binary_response(
    status: u16,
    content_type: &str,
    body: Vec<u8>,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let header = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()).unwrap();
    let cache = Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap();
    Response::from_data(body)
        .with_status_code(StatusCode(status))
        .with_header(header)
        .with_header(cache)
}

fn respond(request: Request, status: u16, content_type: &str, body: Vec<u8>) -> Result<()> {
    request
        .respond(binary_response(status, content_type, body))
        .map_err(|e| MyError::String(e.to_string()))
}

fn split_url(url: &str) -> (String, BTreeMap<String, String>) {
    let (path, query_str) = match url.split_once('?') {
        Some((p, q)) => (p.to_string(), q),
        None => (url.to_string(), ""),
    };
    (path, parse_query(query_str))
}

fn parse_query(query: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        out.insert(decode_component(k), decode_component(v));
    }
    out
}

fn decode_component(input: &str) -> String {
    let mut bytes = Vec::with_capacity(input.len());
    let mut chars = input.as_bytes().iter().copied();
    while let Some(b) = chars.next() {
        match b {
            b'+' => bytes.push(b' '),
            b'%' => {
                let hi = chars.next();
                let lo = chars.next();
                if let (Some(hi), Some(lo)) = (hi, lo) {
                    if let (Some(hi), Some(lo)) = (hex(hi), hex(lo)) {
                        bytes.push(hi * 16 + lo);
                    } else {
                        bytes.push(b'%');
                        bytes.push(hi);
                        bytes.push(lo);
                    }
                }
            }
            _ => bytes.push(b),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn with_db<T>(config: &ServeConfig, f: impl FnOnce(&Db) -> Result<T>) -> Result<T> {
    let expected = config.vault_path.as_deref().map(Path::new);
    let db = Db::open_read_only(Path::new(&config.db_path), expected)?;
    f(&db)
}

fn json_response(value: DbValue) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = crate::cli::json::to_string(&value, false);
    binary_response(200, "application/json; charset=utf-8", body.into_bytes())
}

fn json_error(message: &str) -> String {
    crate::cli::json::to_string(
        &DbValue::Table(vec![(
            "error".to_string(),
            DbValue::String(message.to_string()),
        )]),
        false,
    )
}

fn api_index(config: &ServeConfig) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let value = with_db(config, |db| db.get_notes())?;
    Ok(json_response(value))
}

fn api_tags(config: &ServeConfig) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let value = with_db(config, |db| db.get_tag_list())?;
    Ok(json_response(value))
}

fn api_authors(config: &ServeConfig) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let value = with_db(config, |db| db.get_type_notes("author".to_string()))?;
    Ok(json_response(value))
}

fn api_note(config: &ServeConfig, id: &str) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let vault = config.vault_path.as_deref().map(std::path::Path::new);
    let value = with_db(config, |db| render::note_detail(db, id, vault))?;
    Ok(json_response(value))
}

fn api_search(
    config: &ServeConfig,
    query: &BTreeMap<String, String>,
) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let q = query.get("q").map(String::as_str).unwrap_or("").trim();
    if q.is_empty() {
        return Ok(json_response(DbValue::List(vec![])));
    }
    let limit = query
        .get("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(20);
    let opts = semantic_search::SearchOpts {
        limit,
        ..Default::default()
    };
    let expected = config.vault_path.as_deref().map(Path::new);
    let db = Db::open_read_only(Path::new(&config.db_path), expected)?;
    let value = api::search_prompt(&db, &config.db_path, q, None, &opts)?;
    Ok(json_response(value))
}
