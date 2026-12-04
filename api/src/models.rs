use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub psid: String,
    pub page_id: String,
    pub customer_name: Option<String>,
    pub assigned_agent_id: Option<String>,
    pub assigned_agent_name: Option<String>,
    pub last_message_preview: Option<String>,
    pub last_message_at: Option<DateTime<Utc>>,
    pub unread_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub direction: String,
    pub body: String,
    pub mid: Option<String>,
    pub sender_agent_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub agent: Agent,
}

#[derive(Debug, Deserialize)]
pub struct SendReplyRequest {
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct AssignRequest {
    pub agent_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MetaWebhook {
    pub object: Option<String>,
    pub entry: Option<Vec<MetaEntry>>,
}

#[derive(Debug, Deserialize)]
pub struct MetaEntry {
    pub id: Option<String>,
    pub messaging: Option<Vec<MetaMessaging>>,
}

#[derive(Debug, Deserialize)]
pub struct MetaMessaging {
    pub sender: Option<MetaId>,
    #[allow(dead_code)]
    pub recipient: Option<MetaId>,
    pub timestamp: Option<i64>,
    pub message: Option<MetaMessage>,
}

#[derive(Debug, Deserialize)]
pub struct MetaId {
    pub id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MetaMessage {
    pub mid: Option<String>,
    pub text: Option<String>,
    pub is_echo: Option<bool>,
}
