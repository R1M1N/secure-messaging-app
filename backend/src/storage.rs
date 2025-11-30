use sqlx::{Sqlite, Pool};
use rusqlite::{Connection, Result as RusqliteResult, params};
use uuid::Uuid;
use std::path::Path;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};

use crate::models::*;

pub mod database {
    use super::*;

    /// Database service that manages SQLite operations
    pub struct Database {
        pub pool: Pool<Sqlite>,
        connection: RwLock<Connection>,
    }

    impl Database {
        /// Initialize database with migrations
        pub async fn new(db_path: &str) -> Result<Self, sqlx::Error> {
            let database_url = format!("sqlite:{}", db_path);
            
            // Create connection pool
            let pool = Pool::new(&database_url).await?;
            
            // Create direct connection for synchronous operations
            let connection = Connection::open(db_path)?;
            
            // Run migrations
            Self::create_tables(&connection)?;
            
            Ok(Self {
                pool,
                connection: RwLock::new(connection),
            })
        }

        /// Create database tables
        fn create_tables(connection: &Connection) -> RusqliteResult<()> {
            connection.execute_batch(r#"
                -- Users table
                CREATE TABLE IF NOT EXISTS users (
                    id BLOB PRIMARY KEY,
                    username TEXT UNIQUE NOT NULL,
                    display_name TEXT NOT NULL,
                    public_key BLOB NOT NULL,
                    created_at TEXT NOT NULL,
                    last_seen TEXT NOT NULL,
                    online_status TEXT NOT NULL DEFAULT 'Offline',
                    is_verified BOOLEAN NOT NULL DEFAULT FALSE
                );

                -- Messages table
                CREATE TABLE IF NOT EXISTS messages (
                    id BLOB PRIMARY KEY,
                    sender_id BLOB NOT NULL,
                    recipient_id BLOB,
                    channel_id BLOB,
                    content TEXT NOT NULL,
                    message_type TEXT NOT NULL,
                    encryption_method TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    encrypted BOOLEAN NOT NULL DEFAULT FALSE,
                    mesh_path TEXT
                );

                -- Channels table
                CREATE TABLE IF NOT EXISTS channels (
                    id BLOB PRIMARY KEY,
                    name TEXT NOT NULL,
                    description TEXT,
                    created_by BLOB NOT NULL,
                    is_public BOOLEAN NOT NULL DEFAULT FALSE,
                    created_at TEXT NOT NULL,
                    member_count INTEGER NOT NULL DEFAULT 0
                );

                -- P2P Nodes table
                CREATE TABLE IF NOT EXISTS p2p_nodes (
                    id BLOB PRIMARY KEY,
                    peer_id TEXT UNIQUE NOT NULL,
                    multiaddr TEXT NOT NULL,
                    public_key BLOB NOT NULL,
                    last_seen TEXT NOT NULL,
                    is_relay BOOLEAN NOT NULL DEFAULT FALSE,
                    battery_level INTEGER,
                    is_mesh_node BOOLEAN NOT NULL DEFAULT FALSE
                );

                -- Mesh connections table
                CREATE TABLE IF NOT EXISTS mesh_connections (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    from_peer_id TEXT NOT NULL,
                    to_peer_id TEXT NOT NULL,
                    connection_type TEXT NOT NULL,
                    signal_strength INTEGER NOT NULL,
                    created_at TEXT NOT NULL
                );

                -- Encrypted messages table
                CREATE TABLE IF NOT EXISTS encrypted_messages (
                    message_id BLOB PRIMARY KEY,
                    encrypted_content BLOB NOT NULL,
                    key_id TEXT NOT NULL,
                    iv BLOB NOT NULL,
                    signature BLOB NOT NULL,
                    created_at TEXT NOT NULL,
                    FOREIGN KEY(message_id) REFERENCES messages(id)
                );

                -- Message analysis table (for AI features)
                CREATE TABLE IF NOT EXISTS message_analysis (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    message_id BLOB NOT NULL,
                    sentiment_score REAL,
                    spam_probability REAL,
                    language_detected TEXT,
                    has_threats BOOLEAN,
                    compressed BOOLEAN,
                    compression_ratio REAL,
                    FOREIGN KEY(message_id) REFERENCES messages(id)
                );

                -- Smart replies table
                CREATE TABLE IF NOT EXISTS smart_replies (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    message_id BLOB NOT NULL,
                    replies TEXT NOT NULL, -- JSON array
                    confidence_scores TEXT NOT NULL, -- JSON array
                    context_used TEXT,
                    created_at TEXT NOT NULL,
                    FOREIGN KEY(message_id) REFERENCES messages(id)
                );

                -- Indexes for better performance
                CREATE INDEX IF NOT EXISTS idx_messages_sender ON messages(sender_id);
                CREATE INDEX IF NOT EXISTS idx_messages_recipient ON messages(recipient_id);
                CREATE INDEX IF NOT EXISTS idx_messages_created_at ON messages(created_at);
                CREATE INDEX IF NOT EXISTS idx_users_username ON users(username);
                CREATE INDEX IF NOT EXISTS idx_p2p_nodes_peer_id ON p2p_nodes(peer_id);
                CREATE INDEX IF NOT EXISTS idx_mesh_connections_peer ON mesh_connections(from_peer_id, to_peer_id);
            "#)?;

            Ok(())
        }

        /// Save user to database
        pub async fn save_user(&self, user: &User) -> Result<(), sqlx::Error> {
            sqlx::query!(
                r#"
                INSERT OR REPLACE INTO users 
                (id, username, display_name, public_key, created_at, last_seen, online_status, is_verified)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                user.id.as_bytes(),
                user.username,
                user.display_name,
                user.public_key,
                user.created_at.to_rfc3339(),
                user.last_seen.to_rfc3339(),
                format!("{:?}", user.online_status),
                user.is_verified
            )
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Get user by ID
        pub async fn get_user(&self, user_id: Uuid) -> Result<Option<User>, sqlx::Error> {
            let row = sqlx::query!(
                r#"
                SELECT id, username, display_name, public_key, created_at, last_seen, online_status, is_verified
                FROM users WHERE id = ?
                "#,
                user_id.as_bytes()
            )
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = row {
                let user = User {
                    id: Uuid::from_slice(&row.id).unwrap(),
                    username: row.username,
                    display_name: row.display_name,
                    public_key: row.public_key,
                    created_at: DateTime::parse_from_rfc3339(&row.created_at)
                        .unwrap()
                        .with_timezone(&Utc),
                    last_seen: DateTime::parse_from_rfc3339(&row.last_seen)
                        .unwrap()
                        .with_timezone(&Utc),
                    online_status: serde_json::from_str(&format!("\"{}\"", row.online_status))
                        .unwrap_or(OnlineStatus::Offline),
                    is_verified: row.is_verified,
                };
                Ok(Some(user))
            } else {
                Ok(None)
            }
        }

        /// Get user by username
        pub async fn get_user_by_username(&self, username: &str) -> Result<Option<User>, sqlx::Error> {
            let row = sqlx::query!(
                r#"
                SELECT id, username, display_name, public_key, created_at, last_seen, online_status, is_verified
                FROM users WHERE username = ?
                "#,
                username
            )
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = row {
                let user = User {
                    id: Uuid::from_slice(&row.id).unwrap(),
                    username: row.username,
                    display_name: row.display_name,
                    public_key: row.public_key,
                    created_at: DateTime::parse_from_rfc3339(&row.created_at)
                        .unwrap()
                        .with_timezone(&Utc),
                    last_seen: DateTime::parse_from_rfc3339(&row.last_seen)
                        .unwrap()
                        .with_timezone(&Utc),
                    online_status: serde_json::from_str(&format!("\"{}\"", row.online_status))
                        .unwrap_or(OnlineStatus::Offline),
                    is_verified: row.is_verified,
                };
                Ok(Some(user))
            } else {
                Ok(None)
            }
        }

        /// Save message to database
        pub async fn save_message(&self, message: &Message) -> Result<(), sqlx::Error> {
            sqlx::query!(
                r#"
                INSERT OR REPLACE INTO messages
                (id, sender_id, recipient_id, channel_id, content, message_type, encryption_method, created_at, encrypted, mesh_path)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                message.id.as_bytes(),
                message.sender_id.as_bytes(),
                message.recipient_id.map(|id| id.as_bytes()),
                message.channel_id.map(|id| id.as_bytes()),
                message.content,
                format!("{:?}", message.message_type),
                format!("{:?}", message.encryption_method),
                message.created_at.to_rfc3339(),
                message.encrypted,
                message.mesh_path.as_ref().map(|p| p.join(","))
            )
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Get messages for a user (direct messages)
        pub async fn get_direct_messages(&self, user_id: Uuid) -> Result<Vec<Message>, sqlx::Error> {
            let rows = sqlx::query!(
                r#"
                SELECT id, sender_id, recipient_id, channel_id, content, message_type, encryption_method, created_at, encrypted, mesh_path
                FROM messages 
                WHERE recipient_id = ? OR sender_id = ?
                ORDER BY created_at DESC
                LIMIT 100
                "#,
                user_id.as_bytes(),
                user_id.as_bytes()
            )
            .fetch_all(&self.pool)
            .await?;

            let mut messages = Vec::new();
            for row in rows {
                let message = Message {
                    id: Uuid::from_slice(&row.id).unwrap(),
                    sender_id: Uuid::from_slice(&row.sender_id).unwrap(),
                    recipient_id: row.recipient_id.map(|id| Uuid::from_slice(&id).unwrap()),
                    channel_id: row.channel_id.map(|id| Uuid::from_slice(&id).unwrap()),
                    content: row.content,
                    message_type: serde_json::from_str(&format!("\"{}\"", row.message_type))
                        .unwrap_or(MessageType::Direct),
                    encryption_method: serde_json::from_str(&format!("\"{}\"", row.encryption_method))
                        .unwrap_or(EncryptionMethod::SignalProtocol),
                    created_at: DateTime::parse_from_rfc3339(&row.created_at)
                        .unwrap()
                        .with_timezone(&Utc),
                    encrypted: row.encrypted,
                    mesh_path: row.mesh_path.map(|p| p.split(',').map(|s| s.to_string()).collect()),
                };
                messages.push(message);
            }

            Ok(messages)
        }

        /// Save P2P node information
        pub async fn save_p2p_node(&self, node: &NodeInfo) -> Result<(), sqlx::Error> {
            sqlx::query!(
                r#"
                INSERT OR REPLACE INTO p2p_nodes
                (id, peer_id, multiaddr, public_key, last_seen, is_relay, battery_level, is_mesh_node)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                Uuid::new_v4().as_bytes(),
                node.peer_id,
                node.multiaddr,
                node.public_key,
                node.last_seen.to_rfc3339(),
                node.is_relay,
                node.battery_level,
                node.is_mesh_node
            )
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Get all P2P nodes
        pub async fn get_all_p2p_nodes(&self) -> Result<Vec<NodeInfo>, sqlx::Error> {
            let rows = sqlx::query!(
                r#"
                SELECT id, peer_id, multiaddr, public_key, last_seen, is_relay, battery_level, is_mesh_node
                FROM p2p_nodes
                ORDER BY last_seen DESC
                LIMIT 1000
                "#
            )
            .fetch_all(&self.pool)
            .await?;

            let mut nodes = Vec::new();
            for row in rows {
                let node = NodeInfo {
                    peer_id: row.peer_id,
                    multiaddr: row.multiaddr,
                    public_key: row.public_key,
                    last_seen: DateTime::parse_from_rfc3339(&row.last_seen)
                        .unwrap()
                        .with_timezone(&Utc),
                    is_relay: row.is_relay,
                    battery_level: row.battery_level,
                    is_mesh_node: row.is_mesh_node,
                };
                nodes.push(node);
            }

            Ok(nodes)
        }

        /// Save encrypted message
        pub async fn save_encrypted_message(&self, encrypted: &EncryptedMessage) -> Result<(), sqlx::Error> {
            sqlx::query!(
                r#"
                INSERT OR REPLACE INTO encrypted_messages
                (message_id, encrypted_content, key_id, iv, signature, created_at)
                VALUES (?, ?, ?, ?, ?, ?)
                "#,
                encrypted.message_id.as_bytes(),
                encrypted.encrypted_content,
                encrypted.encryption_metadata.key_id,
                encrypted.encryption_metadata.iv,
                encrypted.signature,
                encrypted.encryption_metadata.created_at.to_rfc3339()
            )
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Get encrypted message by ID
        pub async fn get_encrypted_message(&self, message_id: Uuid) -> Result<Option<EncryptedMessage>, sqlx::Error> {
            let row = sqlx::query!(
                r#"
                SELECT message_id, encrypted_content, key_id, iv, signature, created_at
                FROM encrypted_messages WHERE message_id = ?
                "#,
                message_id.as_bytes()
            )
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = row {
                let encrypted_message = EncryptedMessage {
                    message_id: Uuid::from_slice(&row.message_id).unwrap(),
                    encrypted_content: row.encrypted_content,
                    encryption_metadata: EncryptionMetadata {
                        method: EncryptionMethod::AES256GCM, // Simplified
                        key_id: row.key_id,
                        iv: row.iv,
                        created_at: DateTime::parse_from_rfc3339(&row.created_at)
                            .unwrap()
                            .with_timezone(&Utc),
                    },
                    signature: row.signature,
                };
                Ok(Some(encrypted_message))
            } else {
                Ok(None)
            }
        }

        /// Clean up old messages and nodes
        pub async fn cleanup_old_data(&self) -> Result<(), sqlx::Error> {
            // Delete messages older than 30 days
            let thirty_days_ago = Utc::now() - chrono::Duration::days(30);
            
            sqlx::query!(
                "DELETE FROM messages WHERE created_at < ?",
                thirty_days_ago.to_rfc3339()
            )
            .execute(&self.pool)
            .await?;

            // Delete P2P nodes not seen for 7 days
            let seven_days_ago = Utc::now() - chrono::Duration::days(7);
            
            sqlx::query!(
                "DELETE FROM p2p_nodes WHERE last_seen < ?",
                seven_days_ago.to_rfc3339()
            )
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Get database statistics
        pub async fn get_stats(&self) -> Result<DatabaseStats, sqlx::Error> {
            let (user_count, message_count, node_count) = sqlx::query!(
                r#"
                SELECT 
                    (SELECT COUNT(*) FROM users) as user_count,
                    (SELECT COUNT(*) FROM messages) as message_count,
                    (SELECT COUNT(*) FROM p2p_nodes) as node_count
                "#
            )
            .fetch_one(&self.pool)
            .await?;

            Ok(DatabaseStats {
                user_count: user_count.unwrap_or(0),
                message_count: message_count.unwrap_or(0),
                node_count: node_count.unwrap_or(0),
                database_size: self.get_database_size().await.unwrap_or(0),
            })
        }

        /// Get database file size in bytes
        async fn get_database_size(&self) -> Result<u64, sqlx::Error> {
            let connection = self.connection.read().await;
            
            // Get database path
            let db_path = connection.path();
            if let Some(path) = db_path {
                if let Ok(metadata) = std::fs::metadata(path) {
                    return Ok(metadata.len());
                }
            }
            
            Ok(0)
        }
    }
}

/// Database statistics
#[derive(Debug, Clone)]
pub struct DatabaseStats {
    pub user_count: i64,
    pub message_count: i64,
    pub node_count: i64,
    pub database_size: u64,
}

/// Database error type
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("Connection failed")]
    ConnectionFailed,
    #[error("Query failed")]
    QueryFailed,
    #[error("Migration failed")]
    MigrationFailed,
    #[error("Constraint violation")]
    ConstraintViolation,
}

impl From<sqlx::Error> for DatabaseError {
    fn from(_: sqlx::Error) -> Self {
        DatabaseError::QueryFailed
    }
}

impl From<rusqlite::Error> for DatabaseError {
    fn from(_: rusqlite::Error) -> Self {
        DatabaseError::ConnectionFailed
    }
}