//! Webhook support for service-gator.
//!
//! Provides fire-and-forget HTTP POST notifications when certain events occur
//! (e.g., a draft PR/MR is created). Webhook URLs are configured via the scope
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
///     "on-pr-created": "http://localhost:8090/prs"
///   }
/// }
/// ```
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct WebhookConfig {
    /// URL to POST when a draft PR/MR is created (GitHub, GitLab, or Forgejo).
    #[serde(default, alias = "on_pr_created")]
    #[serde(rename = "on-pr-created")]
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
/// but does not return an error. Reuses the provided `reqwest::Client` to
/// avoid per-call connection pool allocation.
pub fn fire_on_pr_created(
    config: &WebhookConfig,
    client: &reqwest::Client,
    pr_url: &str,
    pr_title: &str,
) {
    let webhook_url = match &config.on_pr_created {
        Some(url) => url.clone(),
        None => return,
    };

    let payload = PrCreatedPayload {
        url: pr_url.to_string(),
        title: pr_title.to_string(),
    };

    let client = client.clone();
    tokio::spawn(async move {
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
        let json = r#"{"on-pr-created": "http://localhost:8090/prs"}"#;
        let config: WebhookConfig = serde_json::from_str(json).unwrap();
        assert_eq!(
            config.on_pr_created,
            Some("http://localhost:8090/prs".to_string())
        );
    }

    #[test]
    fn test_webhook_config_deserialize_snake_case_alias() {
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
        let client = reqwest::Client::new();
        // Should return immediately without spawning anything
        fire_on_pr_created(&config, &client, "https://github.com/org/repo/pull/1", "Test PR");
    }
}
