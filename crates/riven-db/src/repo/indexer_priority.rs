//! Which indexer's copy of a release is tried first.
//!
//! The same release is usually offered by several indexers, each as its own
//! stream with its own URL. When two copies rank identically, the one that was
//! stored first used to win, so an indexer that answered a little slower never
//! got a download. Each indexer can now carry a `priority` (lower is tried
//! first); it only breaks ties, after rank and resolution. With every priority
//! equal the order is unchanged.

use anyhow::Result;

/// Priority of an indexer that has none set, and of any stream not from a
/// configured indexer.
pub const DEFAULT_INDEXER_PRIORITY: i32 = 100;

/// The site an indexer's URL belongs to: its last two host labels, so the
/// search endpoint (`api.dognzb.cr`) and the download host (`dl.dognzb.cr`)
/// of one indexer match each other. `None` for anything without a host.
pub fn site_of(url: &str) -> Option<String> {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, r)| r);
    let host = rest
        .split(['/', ':', '?', '#'])
        .next()?
        .rsplit('@')
        .next()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') {
        return None;
    }
    let labels: Vec<&str> = host.split('.').collect();
    Some(labels[labels.len().saturating_sub(2)..].join("."))
}

/// A configured priority: a JSON number, or the text a settings form stores.
fn parse_priority(value: &serde_json::Value) -> Option<i32> {
    match value {
        serde_json::Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// `(site, priority)` for each configured indexer, from the newznab plugin's
/// `indexers` setting (stored as an object, or as the JSON text of one).
pub fn priorities_from_setting(setting: &serde_json::Value) -> Vec<(String, i32)> {
    let Some(indexers) = setting.get("indexers") else {
        return Vec::new();
    };
    let from_text;
    let map = match indexers {
        serde_json::Value::Object(map) => map,
        serde_json::Value::String(text) => {
            from_text = serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
            match from_text.as_object() {
                Some(map) => map,
                None => return Vec::new(),
            }
        }
        _ => return Vec::new(),
    };
    let mut out: Vec<(String, i32)> = map
        .values()
        .filter_map(|entry| {
            let site = site_of(entry.get("url")?.as_str()?)?;
            let priority = entry
                .get("priority")
                .and_then(parse_priority)
                .unwrap_or(DEFAULT_INDEXER_PRIORITY);
            Some((site, priority))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The `ORDER BY` term and its bound patterns for a set of priorities, or
/// `None` when they don't differ (nothing to break ties with). `first_param`
/// is the number of the first placeholder the term may use.
pub fn order_term(
    priorities: &[(String, i32)],
    first_param: usize,
) -> Option<(String, Vec<String>)> {
    let first = priorities.first()?.1;
    if priorities.iter().all(|(_, p)| *p == first) {
        return None;
    }
    let mut sql = String::from("CASE");
    let mut patterns = Vec::with_capacity(priorities.len());
    for (index, (site, priority)) in priorities.iter().enumerate() {
        // Host is the site itself or any subdomain of it.
        patterns.push(format!(
            "^[a-z]+://([^/@]*[.])?{}([/:?#]|$)",
            site.replace('.', "[.]")
        ));
        sql.push_str(&format!(
            " WHEN s.magnet ~* ${} THEN {priority}",
            first_param + index
        ));
    }
    sql.push_str(&format!(" ELSE {DEFAULT_INDEXER_PRIORITY} END ASC,"));
    Some((sql, patterns))
}

/// Priorities of the configured indexers, empty when none are configured.
pub async fn load_indexer_priorities() -> Result<Vec<(String, i32)>> {
    Ok(super::get_setting("plugin.newznab")
        .await?
        .map(|v| priorities_from_setting(&v))
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_site_is_the_last_two_host_labels() {
        assert_eq!(
            site_of("https://api.dognzb.cr").as_deref(),
            Some("dognzb.cr")
        );
        assert_eq!(
            site_of("https://dl.dognzb.cr/x?y=1").as_deref(),
            Some("dognzb.cr")
        );
        assert_eq!(
            site_of("Https://nzbfinder.ws").as_deref(),
            Some("nzbfinder.ws")
        );
        assert_eq!(
            site_of("http://user@host.example.com:8080/a").as_deref(),
            Some("example.com")
        );
        assert_eq!(site_of("magnet:?xt=urn:btih:abc"), None);
        assert_eq!(site_of("localhost"), None);
    }

    #[test]
    fn priorities_read_numbers_text_and_a_missing_value() {
        let setting = json!({"indexers": {
            "A": {"url": "https://api.a.example", "apikey": "k", "priority": 5},
            "B": {"url": "https://b.example", "apikey": "k", "priority": "20"},
            "C": {"url": "https://c.example", "apikey": "k"},
        }});
        assert_eq!(
            priorities_from_setting(&setting),
            vec![
                ("a.example".to_string(), 5),
                ("b.example".to_string(), 20),
                ("c.example".to_string(), DEFAULT_INDEXER_PRIORITY),
            ]
        );
    }

    #[test]
    fn the_indexers_setting_may_be_stored_as_json_text() {
        let setting =
            json!({"indexers": "{\"A\": {\"url\": \"https://a.example\", \"priority\": 3}}"});
        assert_eq!(
            priorities_from_setting(&setting),
            vec![("a.example".to_string(), 3)]
        );
        assert!(priorities_from_setting(&json!({"indexers": "not json"})).is_empty());
        assert!(priorities_from_setting(&json!({})).is_empty());
    }

    #[test]
    fn equal_priorities_add_no_ordering() {
        let same = vec![("a.example".to_string(), 1), ("b.example".to_string(), 1)];
        assert!(order_term(&same, 2).is_none());
        assert!(order_term(&[], 2).is_none());
    }

    #[test]
    fn different_priorities_order_by_a_case_with_bound_patterns() {
        let p = vec![("a.example".to_string(), 1), ("b.example".to_string(), 2)];
        let (sql, patterns) = order_term(&p, 2).unwrap();
        assert_eq!(
            sql,
            "CASE WHEN s.magnet ~* $2 THEN 1 WHEN s.magnet ~* $3 THEN 2 ELSE 100 END ASC,"
        );
        assert_eq!(patterns.len(), 2);
        assert!(patterns[0].contains("a[.]example"));
    }
}
