use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::config::fraud::FraudConfig;

#[middleware]
pub async fn require_api_key(
    config: laravel::config::Section<FraudConfig>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let expected = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let Some(expected_key) = expected else {
        laravel::abort!(401);
    };

    let provided = request
        .header("x-api-key")
        .map(str::trim)
        .or_else(|| {
            request
                .header("authorization")
                .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
                .map(str::trim)
        });

    let Some(provided_key) = provided else {
        laravel::abort!(401);
    };

    if !constant_time_eq(provided_key.as_bytes(), expected_key.as_bytes()) {
        laravel::abort!(401);
    }

    Ok(next.run(request).await)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= (x ^ y) as usize;
    }
    diff == 0
}
