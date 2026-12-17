use std::{
    collections::HashMap,
    env,
    net::SocketAddr,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode, header::ORIGIN},
    response::{IntoResponse, Json},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

const EVENT_RETENTION_SECONDS: u64 = 7 * 24 * 60 * 60;
const MAX_EVENTS: usize = 50_000;

#[derive(Clone)]
struct AppState {
    events: Arc<RwLock<Vec<Event>>>,
    allowed_origins: Arc<Vec<String>>,
}

#[derive(Clone)]
struct Event {
    site_id: String,
    path: String,
    referrer: Option<String>,
    received_at: u64,
}

#[derive(Deserialize)]
struct IncomingEvent {
    site_id: String,
    path: String,
    referrer: Option<String>,
}

#[derive(Deserialize)]
struct StatsQuery {
    site_id: String,
}

#[derive(Serialize)]
struct DashboardStats {
    site_id: String,
    pageviews: usize,
    pages_count: usize,
    referrers_count: usize,
    top_pages: Vec<CountedValue>,
    top_referrers: Vec<CountedValue>,
    hourly: Vec<HourlyCount>,
}

#[derive(Serialize)]
struct CountedValue {
    value: String,
    count: usize,
}

#[derive(Serialize)]
struct HourlyCount {
    hour: u64,
    views: usize,
}

#[tokio::main]
async fn main() {
    let allowed_origins = env::var("ALLOWED_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:5173".to_owned())
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(str::to_owned)
        .collect();

    let state = AppState {
        events: Arc::new(RwLock::new(Vec::new())),
        allowed_origins: Arc::new(allowed_origins),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/events", post(record_event))
        .route("/api/stats", get(read_stats))
        .route("/tracker.js", get(tracker))
        .layer(DefaultBodyLimit::max(8 * 1024))
        .with_state(state);

    let address = SocketAddr::from(([127, 0, 0, 1], 8080));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("could not bind to 127.0.0.1:8080");
    println!("Yucayeque Analytics API listening on http://{address}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server failed");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

async fn health() -> &'static str {
    "ok"
}

async fn tracker() -> impl IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/javascript; charset=utf-8",
        )],
        include_str!("../tracker/tracker.js"),
    )
}

async fn record_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, StatusCode> {
    require_allowed_origin(&headers, &state.allowed_origins)?;

    let event: IncomingEvent =
        serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    if !valid_site_id(&event.site_id) || !valid_path(&event.path) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let now = now_seconds();
    let mut events = state.events.write().await;
    events.retain(|stored| now.saturating_sub(stored.received_at) <= EVENT_RETENTION_SECONDS);
    if events.len() >= MAX_EVENTS {
        events.remove(0);
    }
    events.push(Event {
        site_id: event.site_id,
        path: event.path,
        referrer: event.referrer.as_deref().and_then(sanitize_referrer),
        received_at: now,
    });

    Ok(StatusCode::NO_CONTENT)
}

async fn read_stats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StatsQuery>,
) -> Result<Json<DashboardStats>, StatusCode> {
    require_allowed_origin(&headers, &state.allowed_origins)?;
    if !valid_site_id(&query.site_id) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let now = now_seconds();
    let events = state.events.read().await;
    let stats = build_stats(&events, &query.site_id, now);
    Ok(Json(stats))
}

fn require_allowed_origin(headers: &HeaderMap, allowed: &[String]) -> Result<(), StatusCode> {
    let origin = headers
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        .ok_or(StatusCode::FORBIDDEN)?;
    if allowed
        .iter()
        .any(|allowed_origin| allowed_origin == origin)
    {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

fn valid_site_id(site_id: &str) -> bool {
    !site_id.is_empty()
        && site_id.len() <= 64
        && site_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn valid_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 2048
        && !path.contains(['?', '#'])
        && !path.chars().any(char::is_control)
}

fn sanitize_referrer(referrer: &str) -> Option<String> {
    let (scheme, remainder) = referrer.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = remainder.split('/').next()?;
    if host.is_empty() || host.contains(['@', '?', '#', '\\']) || host.chars().any(char::is_control)
    {
        return None;
    }
    Some(format!("{scheme}://{host}"))
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn build_stats(events: &[Event], site_id: &str, now: u64) -> DashboardStats {
    let since = now.saturating_sub(24 * 60 * 60);
    let mut pages = HashMap::<String, usize>::new();
    let mut referrers = HashMap::<String, usize>::new();
    let mut hours = HashMap::<u64, usize>::new();
    let mut pageviews = 0;

    for event in events.iter().filter(|event| {
        event.site_id == site_id && event.received_at >= since && event.received_at <= now
    }) {
        pageviews += 1;
        *pages.entry(event.path.clone()).or_default() += 1;
        if let Some(referrer) = &event.referrer {
            *referrers.entry(referrer.clone()).or_default() += 1;
        }
        *hours.entry(event.received_at / 3600 * 3600).or_default() += 1;
    }

    let mut hourly: Vec<_> = (0..=24)
        .map(|offset| {
            let hour = now / 3600 * 3600 - offset * 3600;
            HourlyCount {
                hour,
                views: hours.get(&hour).copied().unwrap_or_default(),
            }
        })
        .collect();
    hourly.reverse();
    let pages_count = pages.len();
    let referrers_count = referrers.len();

    DashboardStats {
        site_id: site_id.to_owned(),
        pageviews,
        pages_count,
        referrers_count,
        top_pages: top_values(pages),
        top_referrers: top_values(referrers),
        hourly,
    }
}

fn top_values(counts: HashMap<String, usize>) -> Vec<CountedValue> {
    let mut values: Vec<_> = counts
        .into_iter()
        .map(|(value, count)| CountedValue { value, count })
        .collect();
    values.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.value.cmp(&right.value))
    });
    values.truncate(5);
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(site_id: &str, path: &str, referrer: Option<&str>, received_at: u64) -> Event {
        Event {
            site_id: site_id.to_owned(),
            path: path.to_owned(),
            referrer: referrer.map(str::to_owned),
            received_at,
        }
    }

    #[test]
    fn stats_count_only_matching_site_and_last_24_hours() {
        let now = 100_000;
        let events = vec![
            event("demo", "/", Some("https://search.example"), now),
            event("demo", "/", Some("https://search.example"), now - 60),
            event("demo", "/about", None, now - 86_401),
            event("other", "/", None, now),
        ];

        let stats = build_stats(&events, "demo", now);
        assert_eq!(stats.pageviews, 2);
        assert_eq!(stats.top_pages[0].value, "/");
        assert_eq!(stats.top_referrers[0].count, 2);
    }

    #[test]
    fn stats_report_all_unique_pages_but_limit_the_top_list() {
        let now = 100_000;
        let events: Vec<_> = (0..7)
            .map(|index| event("demo", &format!("/page-{index}"), None, now))
            .collect();

        let stats = build_stats(&events, "demo", now);
        assert_eq!(stats.pages_count, 7);
        assert_eq!(stats.top_pages.len(), 5);
    }

    #[test]
    fn path_and_site_id_reject_query_strings_and_untrusted_identifiers() {
        assert!(valid_path("/about"));
        assert!(!valid_path("/about?email=person@example.com"));
        assert!(valid_site_id("my_site-1"));
        assert!(!valid_site_id("bad/site"));
    }

    #[test]
    fn referrer_is_reduced_to_its_origin() {
        assert_eq!(
            sanitize_referrer("https://news.example/story?id=1"),
            Some("https://news.example".to_owned())
        );
        assert_eq!(sanitize_referrer("javascript:alert(1)"), None);
        assert_eq!(sanitize_referrer("https://user@example.com/path"), None);
    }
}
