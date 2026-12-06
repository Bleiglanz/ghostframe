use std::collections::HashSet;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use servo::{WebResourceLoad, WebResourceResponse};
use url::Url;

static DOMAINS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    include_str!("blocklist.txt")
        .lines()
        .filter(|l| !l.is_empty())
        .collect()
});

static BLOCKED_COUNT: AtomicU64 = AtomicU64::new(0);

const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "dclid", "msclkid", "mc_eid", "mc_cid", "igsh", "igshid", "si", "yclid",
    "oly_enc_id", "oly_anon_id", "_hsenc", "_hsmi", "vero_id", "mkt_tok", "s_cid", "ref_src",
    "ref_url",
];

pub fn blocked_count() -> u64 {
    BLOCKED_COUNT.load(Ordering::Relaxed)
}

pub fn reset_blocked_count() {
    BLOCKED_COUNT.store(0, Ordering::Relaxed);
}

pub fn is_blocked(host: &str) -> bool {
    let mut h = host.trim_end_matches('.');
    loop {
        if DOMAINS.contains(h) {
            return true;
        }
        let Some((_, parent)) = h.split_once('.') else {
            return false;
        };
        h = parent;
    }
}

pub fn strip_tracking(mut url: Url) -> Url {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if pairs.is_empty() {
        return url;
    }
    let kept: Vec<(String, String)> = pairs
        .iter()
        .filter(|(k, _)| {
            let low = k.to_ascii_lowercase();
            !low.starts_with("utm_") && !TRACKING_PARAMS.contains(&low.as_str())
        })
        .cloned()
        .collect();
    if kept.len() != pairs.len() {
        if kept.is_empty() {
            url.set_query(None);
        } else {
            url.query_pairs_mut().clear().extend_pairs(kept);
        }
        crate::vlog!("[track] cleaned URL -> {url}");
    }
    url
}

pub fn maybe_block(load: WebResourceLoad) {
    if load.request().url.host_str().is_some_and(is_blocked) {
        let url = load.request().url.as_url().clone();
        BLOCKED_COUNT.fetch_add(1, Ordering::Relaxed);
        crate::vlog!("[adblock] blocked {url}");
        load.intercept(WebResourceResponse::new(url)).cancel();
    }
}
