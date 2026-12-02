use laravel::prelude::*;
use serde_json::json;

pub async fn show() -> impl IntoResponse {
    Json(json!({ "status": "ok" }))
}
