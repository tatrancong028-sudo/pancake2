use crate::config::Config;
use crate::error::{AppError, AppResult};
use serde::Deserialize;
use serde_json::json;

#[derive(Clone)]
pub struct GraphClient {
    http: reqwest::Client,
    page_access_token: String,
    graph_version: String,
}

#[derive(Debug, Deserialize)]
struct SendResponse {
    message_id: Option<String>,
}

impl GraphClient {
    pub fn new(config: &Config) -> Self {
        Self {
            http: reqwest::Client::new(),
            page_access_token: config.meta_page_access_token.clone(),
            graph_version: config.meta_graph_version.clone(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.page_access_token.is_empty()
    }

    pub async fn send_text(&self, psid: &str, text: &str) -> AppResult<Option<String>> {
        if !self.is_configured() {
            tracing::warn!(
                "META_PAGE_ACCESS_TOKEN unset — storing outbound message locally only (psid={psid})"
            );
            return Ok(None);
        }

        let url = format!(
            "https://graph.facebook.com/{}/me/messages",
            self.graph_version
        );
        let payload = json!({
            "recipient": { "id": psid },
            "messaging_type": "RESPONSE",
            "message": { "text": text },
        });

        let response = self
            .http
            .post(&url)
            .query(&[("access_token", &self.page_access_token)])
            .json(&payload)
            .send()
            .await
            .map_err(AppError::internal)?;

        let status = response.status();
        let body = response.text().await.map_err(AppError::internal)?;
        if !status.is_success() {
            return Err(AppError::BadRequest(format!(
                "Graph API error ({status}): {body}"
            )));
        }

        let parsed: SendResponse = serde_json::from_str(&body).unwrap_or(SendResponse {
            message_id: None,
        });
        Ok(parsed.message_id)
    }
}
