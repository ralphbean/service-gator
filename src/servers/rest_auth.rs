//! Simple authentication middleware for REST API server.

use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use tokio::sync::watch;

use crate::auth::ServerConfig;
use crate::config_watcher::DynamicConfig;
use crate::mcp::ResolvedScopes;

/// Simple authentication middleware state.
#[derive(Clone)]
pub struct RestAuthState {
    pub config: ServerConfig,
    /// Dynamic config receiver for live reload support.
    pub dynamic: watch::Receiver<DynamicConfig>,
}

/// Authentication middleware function for the REST server.
/// This is a simplified version that always uses the current scopes from the watcher.
/// TODO: Add JWT token validation when needed.
pub async fn rest_auth_middleware(
    State(auth_state): State<RestAuthState>,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // Get current scopes from the watcher (supports live reload)
    let scopes = auth_state.dynamic.borrow().scopes.clone();

    // Insert resolved scopes into request extensions
    req.extensions_mut().insert(ResolvedScopes(scopes));

    // Continue to the next middleware/handler
    Ok(next.run(req).await)
}

impl RestAuthState {
    pub fn new(config: ServerConfig, dynamic: watch::Receiver<DynamicConfig>) -> Self {
        Self { config, dynamic }
    }
}
