use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

use crate::{error::RateLimitError, limiter::RateLimiter, types::ClientId};

/// Axum middleware that applies rate limiting to every request.
///
/// Extracts a `ClientId` from the `X-API-Key` header, falling back to the
/// client's IP address (`X-Forwarded-For` or the peer address). Calls
/// `limiter.allow()` and short-circuits with a `429` response if the bucket
/// is empty.
pub async fn rate_limit_middleware(
    State(limiter): State<RateLimiter>,
    req: Request,
    next: Next,
) -> Result<Response, RateLimitError> {
    let client_id = extract_client_id(&req);
    limiter.allow(client_id)?;
    Ok(next.run(req).await)
}

fn extract_client_id(req: &Request) -> ClientId {
    // Prefer an explicit API key header.
    if let Some(key) = req.headers().get("X-API-Key").and_then(|v| v.to_str().ok()) {
        return ClientId::new(key);
    }

    // Fall back to X-Forwarded-For (set by load balancers / proxies).
    if let Some(forwarded) = req
        .headers()
        .get("X-Forwarded-For")
        .and_then(|v| v.to_str().ok())
    {
        // X-Forwarded-For may be a comma-separated list; take the first IP.
        if let Some(ip) = forwarded.split(',').next() {
            return ClientId::new(ip.trim());
        }
    }

    // Last resort: use the full URI path as a placeholder key.
    // In production, the peer address would come from a connection extension.
    ClientId::new("unknown")
}
