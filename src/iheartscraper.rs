use anyhow::{anyhow, Error};
use reqwest::blocking::Client;
use scraper::{Html, Selector};
use serde_json::Value;

const IHEARTCHRISTMAS: &str = "https://www.iheart.com/live/iheart-christmas-classics-6137/?embed=true";
pub fn get_iheart_christmas_url() -> Result<String, Error> {
    let client = Client::new();
    let html = client.get(IHEARTCHRISTMAS).send()?.text()?;

    let document = Html::parse_document(&html);
    let selector = Selector::parse("script").unwrap();

    let mut found_json: Option<Value> = None;

    // Try every <script> tag's text
    for script in document.select(&selector) {
        let text = script.text().collect::<String>().trim().to_string();

        // Skip tiny or non-JSON scripts
        if text.len() < 50 { continue; }

        // Try to parse as JSON
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if contains_streams(&v) {
                found_json = Some(v);
                break;
            }
        }
    }

    let json = match found_json {
        Some(j) => j,
        None => {
            return Err(anyhow!("Could not find `streams`."));
        }
    };

    // Extract the "streams" block
    if let Some(streams) = find_streams(&json) {
        if let Some(hls) = streams.get("hls_stream") {
            return Ok(hls.as_str().unwrap().to_string());
        }
        Err(anyhow!("Could not find `hls_stream`."))
    } else {
        Err(anyhow!("No `hls_stream` object found inside JSON."))
    }
}

/// Recursively check if JSON contains "streams"
fn contains_streams(v: &Value) -> bool {
    match v {
        Value::Object(map) => {
            if map.contains_key("streams") {
                return true;
            }
            map.values().any(|x| contains_streams(x))
        }
        Value::Array(arr) => arr.iter().any(|x| contains_streams(x)),
        _ => false,
    }
}

/// Recursively locate the "streams" object
fn find_streams(v: &Value) -> Option<&Value> {
    match v {
        Value::Object(map) => {
            if let Some(s) = map.get("streams") { return Some(s); }
            for val in map.values() {
                if let Some(f) = find_streams(val) { return Some(f); }
            }
            None
        }
        Value::Array(arr) => {
            for val in arr {
                if let Some(f) = find_streams(val) { return Some(f); }
            }
            None
        }
        _ => None,
    }
}