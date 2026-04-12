use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

/// Core message structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub sender_id: Uuid,
    pub recipient_id: Option<Uuid>,
    pub channel_id: Option<Uuid>,
    pub content: String,
    pub message_type: MessageType,
    pub encryption_method: EncryptionMethod,
    pub created_at: DateTime<Utc>,
    pub encrypted: bool,
    pub mesh_path: Option<Vec<String>>,
}

impl Message {
    pub fn new(
        sender_id: Uuid,
        content: String,
        message_type: MessageType,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            sender_id,
            recipient_id: None,
            channel_id: None,
            content,
            message_type,
            encryption_method: EncryptionMethod::SignalProtocol,
            created_at: Utc::now(),
            encrypted: false,
            mesh_path: None,
        }
    }

    pub fn to_direct_message(
        sender_id: Uuid,
        recipient_id: Uuid,
        content: String,
    ) -> Self {
        let mut message = Message::new(sender_id, content, MessageType::Direct);
        message.recipient_id = Some(recipient_id);
        message
    }

    pub fn to_channel_message(
        sender_id: Uuid,
        channel_id: Uuid,
        content: String,
    ) -> Self {
        let mut message = Message::new(sender_id, content, MessageType::Channel);
        message.channel_id = Some(channel_id);
        message
    }
}

/// User structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub created_at: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub online_status: OnlineStatus,
    pub is_verified: bool,
}

impl User {
    pub fn new(username: String, display_name: String, public_key: Vec<u8>) -> Self {
        Self {
            id: Uuid::new_v4(),
            username,
            display_name,
            public_key,
            created_at: Utc::now(),
            last_seen: Utc::now(),
            online_status: OnlineStatus::Offline,
            is_verified: false,
        }
    }
}

/// Channel structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_by: Uuid,
    pub is_public: bool,
    pub created_at: DateTime<Utc>,
    pub member_count: u64,
}

/// P2P Node information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeInfo {
    pub peer_id: String,
    pub multiaddr: String,
    pub public_key: Vec<u8>,
    pub last_seen: DateTime<Utc>,
    pub is_relay: bool,
    pub battery_level: Option<u8>,
    pub is_mesh_node: bool,
}

/// Mesh network topology
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshTopology {
    pub nodes: Vec<NodeInfo>,
    pub connections: Vec<MeshConnection>,
    pub last_updated: DateTime<Utc>,
}

/// Mesh network connection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshConnection {
    pub from_peer_id: String,
    pub to_peer_id: String,
    pub connection_type: ConnectionType,
    pub signal_strength: u8,
    pub created_at: DateTime<Utc>,
}

/// Message routing path
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshPath {
    pub path: Vec<String>, // Sequence of peer IDs
    pub total_hops: u8,
    pub estimated_delay_ms: u64,
}

/// Enums

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MessageType {
    Direct,
    Channel,
    System,
    Emergency,
    File,
    Voice,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EncryptionMethod {
    SignalProtocol,
    AES256GCM,
    ChaCha20Poly1305,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OnlineStatus {
    Online,
    Away,
    Busy,
    Offline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ConnectionType {
    Bluetooth,
    WiFiDirect,
    Internet,
    LoRa,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MeshMessageType {
    Discovery,
    Join,
    Leave,
    Heartbeat,
    Data,
    Routing,
}

// API Request/Response structures

#[derive(Debug, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<String>,
    pub message: Option<String>,
}

impl<T> ApiResponse<T> {
    pub fn success(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
            message: None,
        }
    }

    pub fn error(error: String) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(error),
            message: None,
        }
    }

    pub fn with_message(success: bool, message: String) -> Self {
        Self {
            success,
            data: None,
            error: None,
            message: Some(message),
        }
    }
}

// WebSocket message types
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum WebSocketMessage {
    #[serde(rename = "message")]
    Message {
        id: Uuid,
        sender_id: Uuid,
        content: String,
        message_type: MessageType,
    },
    #[serde(rename = "presence")]
    Presence {
        user_id: Uuid,
        status: OnlineStatus,
    },
    #[serde(rename = "typing")]
    Typing {
        user_id: Uuid,
        channel_id: Option<Uuid>,
        is_typing: bool,
    },
    #[serde(rename = "connect")]
    Connect { user_id: Uuid },
    #[serde(rename = "disconnect")]
    Disconnect { user_id: Uuid },
}

// Crypto-related structures

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedMessage {
    pub message_id: Uuid,
    pub encrypted_content: Vec<u8>,
    pub encryption_metadata: EncryptionMetadata,
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionMetadata {
    pub method: EncryptionMethod,
    pub key_id: String,
    pub iv: Vec<u8>,
    pub created_at: DateTime<Utc>,
}

// AI-related structures

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageAnalysis {
    pub message_id: Uuid,
    pub sentiment_score: f64,
    pub spam_probability: f64,
    pub language_detected: String,
    pub has_threats: bool,
    pub compressed: bool,
    pub compression_ratio: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartReply {
    pub message_id: Uuid,
    pub replies: Vec<String>,
    pub confidence_scores: Vec<f64>,
    pub context_used: String,
}