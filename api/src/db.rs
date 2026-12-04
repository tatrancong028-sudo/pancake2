use crate::error::{AppError, AppResult};
use crate::models::{Agent, Conversation, Message};
use chrono::{TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use uuid::Uuid;

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &str) -> AppResult<Self> {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(AppError::internal)?;
            }
        }
        let conn = Connection::open(path).map_err(AppError::internal)?;
        conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            ",
        )
        .map_err(AppError::internal)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        db.seed_agents()?;
        Ok(db)
    }

    fn lock(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::internal("database lock poisoned"))
    }

    fn migrate(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS agents (
                id TEXT PRIMARY KEY,
                email TEXT NOT NULL UNIQUE,
                name TEXT NOT NULL,
                role TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                psid TEXT NOT NULL,
                page_id TEXT NOT NULL,
                customer_name TEXT,
                assigned_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
                last_message_preview TEXT,
                last_message_at TEXT,
                unread_count INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                UNIQUE(psid, page_id)
            );

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                direction TEXT NOT NULL,
                body TEXT NOT NULL,
                mid TEXT UNIQUE,
                sender_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_conversations_updated
                ON conversations(updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_messages_conversation
                ON messages(conversation_id, created_at);
            ",
        )
        .map_err(AppError::internal)?;
        Ok(())
    }

    fn seed_agents(&self) -> AppResult<()> {
        let conn = self.lock()?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM agents", [], |r| r.get(0))
            .map_err(AppError::internal)?;
        if count > 0 {
            return Ok(());
        }

        let now = Utc::now().to_rfc3339();
        let seeds = [
            (
                "agent-alice",
                "alice@pancake.local",
                "Alice",
                "agent",
                hash_password("password"),
            ),
            (
                "agent-bob",
                "bob@pancake.local",
                "Bob",
                "agent",
                hash_password("password"),
            ),
            (
                "agent-admin",
                "admin@pancake.local",
                "Admin",
                "admin",
                hash_password("password"),
            ),
        ];
        for (id, email, name, role, password_hash) in seeds {
            conn.execute(
                "INSERT INTO agents (id, email, name, role, password_hash, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, email, name, role, password_hash, now],
            )
            .map_err(AppError::internal)?;
        }
        tracing::info!("seeded demo agents (password: password)");
        Ok(())
    }

    pub fn authenticate(&self, email: &str, password: &str) -> AppResult<Option<Agent>> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, email, name, role, password_hash FROM agents WHERE email = ?1",
                params![email],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(AppError::internal)?;

        let Some((id, email, name, role, password_hash)) = row else {
            return Ok(None);
        };
        if !verify_password(password, &password_hash) {
            return Ok(None);
        }
        Ok(Some(Agent {
            id,
            email,
            name,
            role,
        }))
    }

    pub fn create_session(&self, agent_id: &str) -> AppResult<String> {
        let token = format!("sess_{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO sessions (token, agent_id, created_at) VALUES (?1, ?2, ?3)",
            params![token, agent_id, now],
        )
        .map_err(AppError::internal)?;
        Ok(token)
    }

    pub fn agent_by_token(&self, token: &str) -> AppResult<Option<Agent>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT a.id, a.email, a.name, a.role
             FROM sessions s
             JOIN agents a ON a.id = s.agent_id
             WHERE s.token = ?1",
            params![token],
            |r| {
                Ok(Agent {
                    id: r.get(0)?,
                    email: r.get(1)?,
                    name: r.get(2)?,
                    role: r.get(3)?,
                })
            },
        )
        .optional()
        .map_err(AppError::internal)
    }

    pub fn list_agents(&self) -> AppResult<Vec<Agent>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, email, name, role FROM agents ORDER BY name")
            .map_err(AppError::internal)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Agent {
                    id: r.get(0)?,
                    email: r.get(1)?,
                    name: r.get(2)?,
                    role: r.get(3)?,
                })
            })
            .map_err(AppError::internal)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(AppError::internal)
    }

    pub fn list_conversations(&self) -> AppResult<Vec<Conversation>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT c.id, c.psid, c.page_id, c.customer_name, c.assigned_agent_id,
                        a.name, c.last_message_preview, c.last_message_at, c.unread_count,
                        c.created_at, c.updated_at
                 FROM conversations c
                 LEFT JOIN agents a ON a.id = c.assigned_agent_id
                 ORDER BY COALESCE(c.last_message_at, c.updated_at) DESC",
            )
            .map_err(AppError::internal)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Conversation {
                    id: r.get(0)?,
                    psid: r.get(1)?,
                    page_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    assigned_agent_id: r.get(4)?,
                    assigned_agent_name: r.get(5)?,
                    last_message_preview: r.get(6)?,
                    last_message_at: parse_opt_dt(r.get(7)?),
                    unread_count: r.get(8)?,
                    created_at: parse_dt(r.get(9)?),
                    updated_at: parse_dt(r.get(10)?),
                })
            })
            .map_err(AppError::internal)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(AppError::internal)
    }

    pub fn get_conversation(&self, id: &str) -> AppResult<Option<Conversation>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT c.id, c.psid, c.page_id, c.customer_name, c.assigned_agent_id,
                    a.name, c.last_message_preview, c.last_message_at, c.unread_count,
                    c.created_at, c.updated_at
             FROM conversations c
             LEFT JOIN agents a ON a.id = c.assigned_agent_id
             WHERE c.id = ?1",
            params![id],
            |r| {
                Ok(Conversation {
                    id: r.get(0)?,
                    psid: r.get(1)?,
                    page_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    assigned_agent_id: r.get(4)?,
                    assigned_agent_name: r.get(5)?,
                    last_message_preview: r.get(6)?,
                    last_message_at: parse_opt_dt(r.get(7)?),
                    unread_count: r.get(8)?,
                    created_at: parse_dt(r.get(9)?),
                    updated_at: parse_dt(r.get(10)?),
                })
            },
        )
        .optional()
        .map_err(AppError::internal)
    }

    pub fn list_messages(&self, conversation_id: &str) -> AppResult<Vec<Message>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, conversation_id, direction, body, mid, sender_agent_id, created_at
                 FROM messages
                 WHERE conversation_id = ?1
                 ORDER BY created_at ASC",
            )
            .map_err(AppError::internal)?;
        let rows = stmt
            .query_map(params![conversation_id], |r| {
                Ok(Message {
                    id: r.get(0)?,
                    conversation_id: r.get(1)?,
                    direction: r.get(2)?,
                    body: r.get(3)?,
                    mid: r.get(4)?,
                    sender_agent_id: r.get(5)?,
                    created_at: parse_dt(r.get(6)?),
                })
            })
            .map_err(AppError::internal)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(AppError::internal)
    }

    pub fn mark_read(&self, conversation_id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE conversations SET unread_count = 0 WHERE id = ?1",
            params![conversation_id],
        )
        .map_err(AppError::internal)?;
        Ok(())
    }

    pub fn assign_conversation(
        &self,
        conversation_id: &str,
        agent_id: Option<&str>,
    ) -> AppResult<Conversation> {
        {
            let conn = self.lock()?;
            if let Some(aid) = agent_id {
                let exists: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM agents WHERE id = ?1",
                        params![aid],
                        |r| r.get(0),
                    )
                    .map_err(AppError::internal)?;
                if exists == 0 {
                    return Err(AppError::BadRequest("agent not found".into()));
                }
            }
            let now = Utc::now().to_rfc3339();
            let updated = conn
                .execute(
                    "UPDATE conversations
                     SET assigned_agent_id = ?1, updated_at = ?2
                     WHERE id = ?3",
                    params![agent_id, now, conversation_id],
                )
                .map_err(AppError::internal)?;
            if updated == 0 {
                return Err(AppError::NotFound);
            }
        }
        self.get_conversation(conversation_id)?
            .ok_or(AppError::NotFound)
    }

    pub fn upsert_inbound_message(
        &self,
        psid: &str,
        page_id: &str,
        body: &str,
        mid: Option<&str>,
        timestamp_ms: Option<i64>,
    ) -> AppResult<(Conversation, Message)> {
        let now = match timestamp_ms {
            Some(ms) => Utc
                .timestamp_millis_opt(ms)
                .single()
                .unwrap_or_else(Utc::now),
            None => Utc::now(),
        };
        let now_s = now.to_rfc3339();
        let preview: String = body.chars().take(120).collect();

        let conn = self.lock()?;

        if let Some(mid) = mid {
            let existing = conn
                .query_row(
                    "SELECT id FROM messages WHERE mid = ?1",
                    params![mid],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(AppError::internal)?;
            if let Some(msg_id) = existing {
                let message = load_message(&conn, &msg_id)?;
                let conversation = load_conversation(&conn, &message.conversation_id)?;
                return Ok((conversation, message));
            }
        }

        let conversation_id = match conn
            .query_row(
                "SELECT id FROM conversations WHERE psid = ?1 AND page_id = ?2",
                params![psid, page_id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(AppError::internal)?
        {
            Some(id) => {
                conn.execute(
                    "UPDATE conversations
                     SET last_message_preview = ?1,
                         last_message_at = ?2,
                         unread_count = unread_count + 1,
                         updated_at = ?2
                     WHERE id = ?3",
                    params![preview, now_s, id],
                )
                .map_err(AppError::internal)?;
                id
            }
            None => {
                let id = format!("conv_{}", Uuid::new_v4());
                let customer_name = format!("Customer {}", &psid[psid.len().saturating_sub(4)..]);
                conn.execute(
                    "INSERT INTO conversations
                     (id, psid, page_id, customer_name, assigned_agent_id,
                      last_message_preview, last_message_at, unread_count, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, 1, ?6, ?6)",
                    params![id, psid, page_id, customer_name, preview, now_s],
                )
                .map_err(AppError::internal)?;
                id
            }
        };

        let message_id = format!("msg_{}", Uuid::new_v4());
        conn.execute(
            "INSERT INTO messages
             (id, conversation_id, direction, body, mid, sender_agent_id, created_at)
             VALUES (?1, ?2, 'inbound', ?3, ?4, NULL, ?5)",
            params![message_id, conversation_id, body, mid, now_s],
        )
        .map_err(AppError::internal)?;

        let conversation = load_conversation(&conn, &conversation_id)?;
        let message = load_message(&conn, &message_id)?;
        Ok((conversation, message))
    }

    pub fn insert_outbound_message(
        &self,
        conversation_id: &str,
        body: &str,
        agent_id: &str,
        mid: Option<&str>,
    ) -> AppResult<Message> {
        let now = Utc::now();
        let now_s = now.to_rfc3339();
        let preview: String = body.chars().take(120).collect();
        let message_id = format!("msg_{}", Uuid::new_v4());

        let conn = self.lock()?;
        let updated = conn
            .execute(
                "UPDATE conversations
                 SET last_message_preview = ?1,
                     last_message_at = ?2,
                     updated_at = ?2
                 WHERE id = ?3",
                params![preview, now_s, conversation_id],
            )
            .map_err(AppError::internal)?;
        if updated == 0 {
            return Err(AppError::NotFound);
        }

        conn.execute(
            "INSERT INTO messages
             (id, conversation_id, direction, body, mid, sender_agent_id, created_at)
             VALUES (?1, ?2, 'outbound', ?3, ?4, ?5, ?6)",
            params![message_id, conversation_id, body, mid, agent_id, now_s],
        )
        .map_err(AppError::internal)?;

        load_message(&conn, &message_id)
    }

    /// Demo helper: inject a fake inbound customer message without Meta.
    pub fn seed_demo_inbound(&self, text: &str) -> AppResult<(Conversation, Message)> {
        self.upsert_inbound_message(
            "demo_psid_1001",
            "demo_page",
            text,
            Some(&format!("demo_mid_{}", Uuid::new_v4())),
            None,
        )
    }
}

fn load_conversation(conn: &Connection, id: &str) -> AppResult<Conversation> {
    conn.query_row(
        "SELECT c.id, c.psid, c.page_id, c.customer_name, c.assigned_agent_id,
                a.name, c.last_message_preview, c.last_message_at, c.unread_count,
                c.created_at, c.updated_at
         FROM conversations c
         LEFT JOIN agents a ON a.id = c.assigned_agent_id
         WHERE c.id = ?1",
        params![id],
        |r| {
            Ok(Conversation {
                id: r.get(0)?,
                psid: r.get(1)?,
                page_id: r.get(2)?,
                customer_name: r.get(3)?,
                assigned_agent_id: r.get(4)?,
                assigned_agent_name: r.get(5)?,
                last_message_preview: r.get(6)?,
                last_message_at: parse_opt_dt(r.get(7)?),
                unread_count: r.get(8)?,
                created_at: parse_dt(r.get(9)?),
                updated_at: parse_dt(r.get(10)?),
            })
        },
    )
    .map_err(AppError::internal)
}

fn load_message(conn: &Connection, id: &str) -> AppResult<Message> {
    conn.query_row(
        "SELECT id, conversation_id, direction, body, mid, sender_agent_id, created_at
         FROM messages WHERE id = ?1",
        params![id],
        |r| {
            Ok(Message {
                id: r.get(0)?,
                conversation_id: r.get(1)?,
                direction: r.get(2)?,
                body: r.get(3)?,
                mid: r.get(4)?,
                sender_agent_id: r.get(5)?,
                created_at: parse_dt(r.get(6)?),
            })
        },
    )
    .map_err(AppError::internal)
}

fn parse_dt(s: String) -> chrono::DateTime<Utc> {
    DateTime::parse_from_rfc3339(&s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn parse_opt_dt(s: Option<String>) -> Option<chrono::DateTime<Utc>> {
    s.map(parse_dt)
}

fn hash_password(password: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"pancake-v1:");
    hasher.update(password.as_bytes());
    hex::encode(hasher.finalize())
}

fn verify_password(password: &str, expected_hash: &str) -> bool {
    hash_password(password) == expected_hash
}

use chrono::DateTime;
