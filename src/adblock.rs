use std::collections::HashSet;
use std::sync::LazyLock;

use servo::{WebResourceLoad, WebResourceResponse};

static DOMAINS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    include_str!("blocklist.txt")
        .lines()
        .filter(|l| !l.is_empty())
        .collect()
});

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

pub fn maybe_block(load: WebResourceLoad) {
    if load.request().url.host_str().is_some_and(is_blocked) {
        let url = load.request().url.as_url().clone();
        let mut resp = WebResourceResponse::new(url);
        resp.status_code = hyper::StatusCode::FORBIDDEN;
        resp.status_message = b"Blocked".to_vec();
        load.intercept(resp).finish();
    }
}
