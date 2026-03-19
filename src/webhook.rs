//! Webhook support for service-gator.
//!
//! Provides fire-and-forget HTTP POST notifications when certain events occur
//! (e.g., a draft PR is created). Webhook URLs are configured via the scope
//! config file and can be updated at runtime via inotify reload.
//!
//! Webhooks are best-effort: failures are logged but never propagated to the
//! caller. This keeps the critical path (MCP tool execution) unaffected.

use serde::{Deserialize, Serialize};

/// Webhook configuration from the scope config file.
///
/// ```json
/// {
///   "scopes": { ... },
///   "webhooks": {
///     "on_pr_created": "http://localhost:8090/prs"
///   }
/// }
/// ```
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct WebhookConfig {
    /// URL to POST when a draft PR is created.
    #[serde(default)]
    pub on_pr_created: Option<String>,
}

/// Payload sent to the `on_pr_created` webhook.
#[derive(Debug, Serialize)]
pub struct PrCreatedPayload {
    pub url: String,
    pub title: String,
}

/// Fire the `on_pr_created` webhook (best-effort, fire-and-forget).
///
/// Spawns a background task so the caller is never blocked. Logs on failure
/// but does not return an error.
pub fn fire_on_pr_created(config: &WebhookConfig, pr_url: &str, pr_title: &str) {
    let webhook_url = match &config.on_pr_created {
        Some(url) => url.clone(),
        None => return,
    };

    let payload = PrCreatedPayload {
        url: pr_url.to_string(),
        title: pr_title.to_string(),
    };

    tokio::spawn(async move {
        let client = match reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(webhook = %webhook_url, error = %e, "failed to build HTTP client for webhook");
                return;
            }
        };

        match client.post(&webhook_url).json(&payload).send().await {
            Ok(resp) if resp.status().is_success() => {
                tracing::info!(
                    webhook = %webhook_url,
                    pr_url = %payload.url,
                    "on_pr_created webhook delivered"
                );
            }
            Ok(resp) => {
                tracing::warn!(
                    webhook = %webhook_url,
                    status = %resp.status(),
                    "on_pr_created webhook returned non-success status"
                );
            }
            Err(e) => {
                tracing::warn!(
                    webhook = %webhook_url,
                    error = %e,
                    "on_pr_created webhook failed"
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_webhook_config_deserialize_empty() {
        let json = "{}";
        let config: WebhookConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.on_pr_created, None);
    }

    #[test]
    fn test_webhook_config_deserialize_with_url() {
        let json = r#"{"on_pr_created": "http://localhost:8090/prs"}"#;
        let config: WebhookConfig = serde_json::from_str(json).unwrap();
        assert_eq!(
            config.on_pr_created,
            Some("http://localhost:8090/prs".to_string())
        );
    }

    #[test]
    fn test_fire_on_pr_created_noop_when_no_url() {
        let config = WebhookConfig::default();
        // Should return immediately without spawning anything
        fire_on_pr_created(&config, "https://github.com/org/repo/pull/1", "Test PR");
    }
}
