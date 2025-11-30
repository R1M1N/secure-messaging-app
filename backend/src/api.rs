use actix_web::{
    web, App, HttpResponse, HttpRequest, Responder, web::Data,
    HttpServer, post, get, delete, put
};
use serde_json::json;
use uuid::Uuid;
use chrono::Utc;

use crate::models::*;
use crate::storage::Database;
use crate::crypto::CryptoService;
use crate::mesh::p2p::MessagingBehaviour;

pub mod server {
    use super::*;
    use crate::crypto::CryptoService;
    use libp2p::PeerId;

    /// Create the app configuration
    pub fn create_app_config(database: Database, peer_id: String) -> AppConfig {
        AppConfig {
            database,
            crypto_service: CryptoService::new(b"demo_master_key_32_bytes_long_for_demo"),
            peer_id,
        }
    }

    /// Application configuration container
    pub struct AppConfig {
        pub database: Database,
        pub crypto_service: CryptoService,
        pub peer_id: String,
    }
}

use crate::server::AppConfig;

// ========================
// User Management Endpoints
// ========================

/// Create a new user
#[post("/api/users")]
async fn create_user(
    user_data: web::Json<serde_json::Value>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;
    let crypto_service = &app_data.crypto_service;

    // Extract user data (simplified - in production validate properly)
    let username = user_data.get("username").and_then(|v| v.as_str()).unwrap_or("");
    let display_name = user_data.get("display_name").and_then(|v| v.as_str()).unwrap_or("");

    if username.is_empty() {
        return HttpResponse::BadRequest()
            .json(json!({"error": "Username is required"}));
    }

    // Generate key pair
    let (private_key, public_key) = match crypto_service.generate_keypair() {
        Ok(keys) => keys,
        Err(_) => return HttpResponse::InternalServerError()
            .json(json!({"error": "Key generation failed"})),
    };

    // Create user
    let user = User::new(
        username.to_string(),
        display_name.to_string(),
        public_key,
    );

    // Save to database
    match database.save_user(&user).await {
        Ok(_) => HttpResponse::Created()
            .json(json!({
                "success": true,
                "data": {
                    "id": user.id.to_string(),
                    "username": user.username,
                    "display_name": user.display_name,
                    "public_key": base64::engine::general_purpose::STANDARD.encode(&user.public_key),
                    "created_at": user.created_at.to_rfc3339()
                },
                "message": "User created successfully"
            })),
        Err(_) => HttpResponse::InternalServerError()
            .json(json!({"error": "Failed to save user"})),
    }
}

/// Get user by ID
#[get("/api/users/{user_id}")]
async fn get_user(
    path: web::Path<String>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;

    match Uuid::parse_str(&path) {
        Ok(user_id) => {
            match database.get_user(user_id).await {
                Ok(Some(user)) => HttpResponse::Ok()
                    .json(ApiResponse::success(json!({
                        "id": user.id.to_string(),
                        "username": user.username,
                        "display_name": user.display_name,
                        "public_key": base64::engine::general_purpose::STANDARD.encode(&user.public_key),
                        "online_status": user.online_status,
                        "last_seen": user.last_seen.to_rfc3339()
                    }))),
                Ok(None) => HttpResponse::NotFound()
                    .json(ApiResponse::error("User not found".to_string())),
                Err(_) => HttpResponse::InternalServerError()
                    .json(ApiResponse::error("Database error".to_string())),
            }
        }
        Err(_) => HttpResponse::BadRequest()
            .json(ApiResponse::error("Invalid user ID".to_string())),
    }
}

/// Get user by username
#[get("/api/users/username/{username}")]
async fn get_user_by_username(
    path: web::Path<String>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;
    let username = path.into_inner();

    match database.get_user_by_username(&username).await {
        Ok(Some(user)) => HttpResponse::Ok()
            .json(ApiResponse::success(json!({
                "id": user.id.to_string(),
                "username": user.username,
                "display_name": user.display_name,
                "public_key": base64::engine::general_purpose::STANDARD.encode(&user.public_key),
                "online_status": user.online_status,
                "last_seen": user.last_seen.to_rfc3339()
            }))),
        Ok(None) => HttpResponse::NotFound()
            .json(ApiResponse::error("User not found".to_string())),
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Database error".to_string())),
    }
}

// ========================
// Message Endpoints
// ========================

/// Send a message
#[post("/api/messages")]
async fn send_message(
    message_data: web::Json<serde_json::Value>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;
    let crypto_service = &app_data.crypto_service;

    // Extract message data (simplified)
    let sender_id = message_data.get("sender_id").and_then(|v| v.as_str()).unwrap_or("");
    let content = message_data.get("content").and_then(|v| v.as_str()).unwrap_or("");
    let message_type = message_data.get("message_type").and_then(|v| v.as_str()).unwrap_or("direct");

    if sender_id.is_empty() || content.is_empty() {
        return HttpResponse::BadRequest()
            .json(json!({"error": "Sender ID and content are required"}));
    }

    // Parse sender ID
    match Uuid::parse_str(sender_id) {
        Ok(sender_uuid) => {
            // Create message
            let mut message = Message::new(
                sender_uuid,
                content.to_string(),
                match message_type {
                    "channel" => MessageType::Channel,
                    "system" => MessageType::System,
                    "emergency" => MessageType::Emergency,
                    _ => MessageType::Direct,
                },
            );

            // Encrypt message
            match crypto_service.encrypt_message(&message) {
                Ok(encrypted_message) => {
                    // Save encrypted message
                    match database.save_encrypted_message(&encrypted_message).await {
                        Ok(_) => {
                            message.encrypted = true;
                            database.save_message(&message).await.ok(); // Ignore errors for demo
                            
                            HttpResponse::Created()
                                .json(ApiResponse::success(json!({
                                    "message_id": message.id.to_string(),
                                    "encrypted": true,
                                    "encryption_method": "AES-256-GCM",
                                    "created_at": message.created_at.to_rfc3339()
                                })))
                        }
                        Err(_) => HttpResponse::InternalServerError()
                            .json(ApiResponse::error("Failed to save encrypted message".to_string())),
                    }
                }
                Err(_) => HttpResponse::InternalServerError()
                    .json(ApiResponse::error("Encryption failed".to_string())),
            }
        }
        Err(_) => HttpResponse::BadRequest()
            .json(ApiResponse::error("Invalid sender ID".to_string())),
    }
}

/// Get direct messages for a user
#[get("/api/messages/direct/{user_id}")]
async fn get_direct_messages(
    path: web::Path<String>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;

    match Uuid::parse_str(&path) {
        Ok(user_id) => {
            match database.get_direct_messages(user_id).await {
                Ok(messages) => {
                    let message_list: Vec<_> = messages.into_iter().map(|msg| {
                        json!({
                            "id": msg.id.to_string(),
                            "sender_id": msg.sender_id.to_string(),
                            "content": msg.content,
                            "message_type": format!("{:?}", msg.message_type),
                            "created_at": msg.created_at.to_rfc3339(),
                            "encrypted": msg.encrypted
                        })
                    }).collect();

                    HttpResponse::Ok()
                        .json(ApiResponse::success(message_list))
                }
                Err(_) => HttpResponse::InternalServerError()
                    .json(ApiResponse::error("Failed to fetch messages".to_string())),
            }
        }
        Err(_) => HttpResponse::BadRequest()
            .json(ApiResponse::error("Invalid user ID".to_string())),
    }
}

// ========================
// P2P Network Endpoints
// ========================

/// Get P2P network status
#[get("/api/network/status")]
async fn get_network_status(
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let peer_id = &app_data.peer_id;
    
    HttpResponse::Ok()
        .json(ApiResponse::success(json!({
            "peer_id": peer_id,
            "status": "online",
            "protocol_version": "1.0.0",
            "capabilities": ["messaging", "mesh-networking", "encryption"],
            "timestamp": Utc::now().to_rfc3339()
        })))
}

/// Get discovered P2P nodes
#[get("/api/network/nodes")]
async fn get_network_nodes(
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;

    match database.get_all_p2p_nodes().await {
        Ok(nodes) => {
            let node_list: Vec<_> = nodes.into_iter().map(|node| {
                json!({
                    "peer_id": node.peer_id,
                    "multiaddr": node.multiaddr,
                    "last_seen": node.last_seen.to_rfc3339(),
                    "is_relay": node.is_relay,
                    "is_mesh_node": node.is_mesh_node
                })
            }).collect();

            HttpResponse::Ok()
                .json(ApiResponse::success(node_list))
        }
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Failed to fetch network nodes".to_string())),
    }
}

/// Register as a P2P node
#[post("/api/network/register")]
async fn register_network_node(
    node_data: web::Json<serde_json::Value>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;

    // Extract node data
    let peer_id = node_data.get("peer_id").and_then(|v| v.as_str()).unwrap_or("");
    let multiaddr = node_data.get("multiaddr").and_then(|v| v.as_str()).unwrap_or("");

    if peer_id.is_empty() {
        return HttpResponse::BadRequest()
            .json(json!({"error": "Peer ID is required"}));
    }

    // Create node info
    let node_info = NodeInfo {
        peer_id: peer_id.to_string(),
        multiaddr: multiaddr.to_string(),
        public_key: vec![], // Would extract from node_data in production
        last_seen: Utc::now(),
        is_relay: false,
        battery_level: None,
        is_mesh_node: true,
    };

    match database.save_p2p_node(&node_info).await {
        Ok(_) => HttpResponse::Created()
            .json(ApiResponse::with_message(true, "Node registered successfully".to_string())),
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Failed to register node".to_string())),
    }
}

// ========================
// Health and Stats Endpoints
// ========================

/// Health check endpoint
#[get("/api/health")]
async fn health_check() -> impl Responder {
    HttpResponse::Ok()
        .json(json!({
            "status": "healthy",
            "timestamp": Utc::now().to_rfc3339(),
            "version": "0.1.0"
        }))
}

/// Get application statistics
#[get("/api/stats")]
async fn get_stats(
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;

    match database.get_stats().await {
        Ok(stats) => HttpResponse::Ok()
            .json(ApiResponse::success(json!({
                "users": stats.user_count,
                "messages": stats.message_count,
                "p2p_nodes": stats.node_count,
                "database_size_bytes": stats.database_size,
                "uptime": "N/A", // Would calculate in production
                "timestamp": Utc::now().to_rfc3339()
            }))),
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Failed to fetch statistics".to_string())),
    }
}

/// Clean up old data
#[post("/api/maintenance/cleanup")]
async fn maintenance_cleanup(
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let database = &app_data.database;

    match database.cleanup_old_data().await {
        Ok(_) => HttpResponse::Ok()
            .json(ApiResponse::with_message(true, "Cleanup completed".to_string())),
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Cleanup failed".to_string())),
    }
}

// ========================
// WebSocket Upgrade Handler
// ========================

/// Upgrade HTTP connection to WebSocket
#[get("/api/ws")]
async fn websocket_handler(
    req: HttpRequest,
    stream: web::Payload,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let peer_id = &app_data.peer_id;
    
    // In a real implementation, you would use actix-web-actors for WebSocket support
    // For now, return a simple response
    HttpResponse::Ok()
        .json(json!({
            "message": "WebSocket endpoint",
            "peer_id": peer_id,
            "protocol": "wss://secure-messaging/ws"
        }))
}

// ========================
// Utility Endpoints
// ========================

/// Test encryption endpoint
#[post("/api/crypto/test")]
async fn test_encryption(
    crypto_data: web::Json<serde_json::Value>,
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let crypto_service = &app_data.crypto_service;

    let message_text = crypto_data.get("message").and_then(|v| v.as_str()).unwrap_or("");

    if message_text.is_empty() {
        return HttpResponse::BadRequest()
            .json(json!({"error": "Message is required"}));
    }

    // Create a test message
    let test_message = Message::new(
        Uuid::new_v4(),
        message_text.to_string(),
        MessageType::Direct,
    );

    match crypto_service.encrypt_message(&test_message) {
        Ok(encrypted) => {
            HttpResponse::Ok()
                .json(ApiResponse::success(json!({
                    "original_message": test_message.content,
                    "encrypted_content": base64::engine::general_purpose::STANDARD.encode(&encrypted.encrypted_content),
                    "encryption_method": format!("{:?}", encrypted.encryption_metadata.method),
                    "key_id": encrypted.encryption_metadata.key_id
                })))
        }
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Encryption test failed".to_string())),
    }
}

/// Generate key pair
#[post("/api/crypto/generate-keys")]
async fn generate_keypair(
    app_data: web::Data<AppConfig>,
) -> impl Responder {
    let crypto_service = &app_data.crypto_service;

    match crypto_service.generate_keypair() {
        Ok((private_key, public_key)) => {
            HttpResponse::Ok()
                .json(ApiResponse::success(json!({
                    "private_key": base64::engine::general_purpose::STANDARD.encode(&private_key),
                    "public_key": base64::engine::general_purpose::STANDARD.encode(&public_key)
                })))
        }
        Err(_) => HttpResponse::InternalServerError()
            .json(ApiResponse::error("Key generation failed".to_string())),
    }
}