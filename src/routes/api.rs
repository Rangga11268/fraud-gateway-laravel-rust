use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{alerts, health, metrics, transactions};
use crate::http::middleware::require_api_key;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/health", health::show);

    route.middleware(require_api_key).group(|route| {
        route.post("/transactions/score", transactions::score);
        route.get("/alerts", alerts::index);
        route.patch("/alerts/{id}", alerts::update);
        route.get("/metrics", metrics::index);
    });
}
