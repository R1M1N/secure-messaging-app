use ring::digest;
use aes_gcm::{Aes256Gcm, Key, Nonce};
use aes_gcm::aead::{Aead, NewAead, OsRng};
use chacha20poly1305::ChaCha20Poly1305;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use base64::{Engine as _, engine::general_purpose};
use prost::{Message, encode};
use prost_types::Any;
use prost_types::Timestamp;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::*;

type HmacSha256 = Hmac<Sha256>;

/// Cryptographic service for handling encryption and decryption
pub struct CryptoService {
    master_key: Vec<u8>,
}

impl CryptoService {
    /// Create new crypto service with derived master key
    pub fn new(master_key: &[u8]) -> Self {
        let derived_key = Self::derive_key(master_key, b"secure_messaging_v1");
        Self {
            master_key: derived_key,
        }
    }

    /// Derive a key from master key using HKDF-like derivation
    fn derive_key(master_key: &[u8], salt: &[u8]) -> Vec<u8> {
        let digest = digest::digest(&digest::SHA256, &[master_key, salt].concat());
        digest.as_ref().to_vec()
    }

    /// Encrypt message using AES-256-GCM
    pub fn encrypt_message(&self, message: &Message) -> Result<EncryptedMessage, CryptoError> {
        let message_data = prost::Message::encode_to_vec(message);
        
        // Generate random key and IV
        let key = Key::from_slice(&self.derive_key(&self.master_key, b"message_key"));
        let iv = Nonce::from_slice(&ring::rand::generate(&OsRng).unwrap().as_ref());
        
        // Encrypt
        let cipher = Aes256Gcm::new(key);
        let encrypted_content = cipher.encrypt(iv, message_data.as_ref())
            .map_err(|_| CryptoError::EncryptionFailed)?;
        
        let encryption_metadata = EncryptionMetadata {
            method: EncryptionMethod::AES256GCM,
            key_id: general_purpose::STANDARD.encode(&self.master_key[0..16]),
            iv: iv.as_slice().to_vec(),
            created_at: chrono::Utc::now(),
        };
        
        // Create signature (simplified - in real implementation use proper signing)
        let mut mac = HmacSha256::new_from_slice(&self.master_key).unwrap();
        mac.update(&encrypted_content);
        let signature = mac.finalize().into_bytes().to_vec();
        
        Ok(EncryptedMessage {
            message_id: message.id,
            encrypted_content,
            encryption_metadata,
            signature,
        })
    }

    /// Decrypt message using AES-256-GCM
    pub fn decrypt_message(&self, encrypted: &EncryptedMessage) -> Result<Message, CryptoError> {
        let key = Key::from_slice(&self.derive_key(&self.master_key, b"message_key"));
        let iv = Nonce::from_slice(&encrypted.encryption_metadata.iv.as_slice());
        
        // Decrypt
        let cipher = Aes256Gcm::new(key);
        let message_data = cipher.decrypt(iv, encrypted.encrypted_content.as_ref())
            .map_err(|_| CryptoError::DecryptionFailed)?;
        
        // Verify signature
        let mut mac = HmacSha256::new_from_slice(&self.master_key).unwrap();
        mac.update(&encrypted.encrypted_content);
        let expected_signature = mac.finalize().into_bytes().to_vec();
        
        if expected_signature != encrypted.signature {
            return Err(CryptoError::SignatureVerificationFailed);
        }
        
        // Parse message
        Message::decode(message_data.as_ref())
            .map_err(|_| CryptoError::MessageDecodeFailed)
    }

    /// Generate key pair for Signal Protocol (simplified)
    pub fn generate_keypair() -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
        let mut private_key = vec![0u8; 32];
        let mut public_key = vec![0u8; 32];
        
        ring::rand::generate(&OsRng).unwrap().fill(&mut private_key);
        
        // Simplified key derivation - in real implementation use proper ECC
        public_key.copy_from_slice(&ring::rand::generate(&OsRng).unwrap().as_ref()[0..32]);
        
        Ok((private_key, public_key))
    }

    /// Derive shared secret (simplified ECDH)
    pub fn derive_shared_secret(&self, private_key: &[u8], public_key: &[u8]) -> Vec<u8> {
        let mut shared = vec![0u8; 32];
        
        // Simplified - in real implementation use proper elliptic curve cryptography
        for i in 0..32.min(public_key.len()) {
            shared[i] = private_key[i] ^ public_key[i];
        }
        
        digest::digest(&digest::SHA256, &shared).as_ref().to_vec()
    }

    /// Hash password using Argon2 (simplified version using SHA256)
    pub fn hash_password(password: &[u8], salt: &[u8]) -> Vec<u8> {
        let combined = [password, salt].concat();
        digest::digest(&digest::SHA256, &combined).as_ref().to_vec()
    }

    /// Generate secure random bytes
    pub fn generate_random_bytes(length: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; length];
        ring::rand::generate(&OsRng).unwrap().fill(&mut bytes);
        bytes
    }

    /// Encrypt with ChaCha20Poly1305 (alternative method)
    pub fn encrypt_message_chacha(&self, message: &Message) -> Result<EncryptedMessage, CryptoError> {
        let message_data = prost::Message::encode_to_vec(message);
        
        let key = chacha20poly1305::Key::from_slice(&self.derive_key(&self.master_key, b"chacha_key"));
        let nonce = chacha20poly1305::Nonce::from_slice(&self.generate_random_bytes(12));
        
        let cipher = ChaCha20Poly1305::new(key);
        let encrypted_content = cipher.encrypt(nonce, message_data.as_ref())
            .map_err(|_| CryptoError::EncryptionFailed)?;
        
        let encryption_metadata = EncryptionMetadata {
            method: EncryptionMethod::ChaCha20Poly1305,
            key_id: general_purpose::STANDARD.encode(&self.master_key[0..16]),
            iv: nonce.as_slice().to_vec(),
            created_at: chrono::Utc::now(),
        };
        
        Ok(EncryptedMessage {
            message_id: message.id,
            encrypted_content,
            encryption_metadata,
            signature: vec![], // Simplified
        })
    }

    /// Compress message data before encryption
    pub fn compress_message_data(data: &[u8]) -> Result<Vec<u8>, CryptoError> {
        // Simple run-length encoding for demo - use proper compression in production
        let mut compressed = Vec::new();
        let mut i = 0;
        
        while i < data.len() {
            let current = data[i];
            let mut count = 1;
            
            while i + count < data.len() && data[i + count] == current && count < 255 {
                count += 1;
            }
            
            compressed.push(count);
            compressed.push(current);
            i += count;
        }
        
        Ok(compressed)
    }

    /// Decompress message data after decryption
    pub fn decompress_message_data(compressed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut decompressed = Vec::new();
        let mut i = 0;
        
        while i < compressed.len() {
            let count = compressed[i] as usize;
            let byte = compressed[i + 1];
            
            for _ in 0..count {
                decompressed.push(byte);
            }
            
            i += 2;
        }
        
        Ok(decompressed)
    }
}

/// Custom error type for cryptographic operations
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("Encryption failed")]
    EncryptionFailed,
    #[error("Decryption failed")]
    DecryptionFailed,
    #[error("Signature verification failed")]
    SignatureVerificationFailed,
    #[error("Message decode failed")]
    MessageDecodeFailed,
    #[error("Invalid key")]
    InvalidKey,
    #[error("Random number generation failed")]
    RandomGenerationFailed,
}

impl From<ring::error::Unspecified> for CryptoError {
    fn from(_: ring::error::Unspecified) -> Self {
        CryptoError::RandomGenerationFailed
    }
}

impl From<prost::DecodeError> for CryptoError {
    fn from(_: prost::DecodeError) -> Self {
        CryptoError::MessageDecodeFailed
    }
}

impl From<prost::EncodeError> for CryptoError {
    fn from(_: prost::EncodeError) -> Self {
        CryptoError::EncryptionFailed
    }
}

/// Signal Protocol message structure (simplified)
#[derive(Debug, Clone, Message)]
#[pb(type_url = "SignalMessage")]
pub struct SignalMessage {
    #[pb(name = "version")]
    pub version: u8,
    #[pb(name = "message")]
    pub message: Vec<u8>,
    #[pb(name = "signature")]
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone, Message)]
#[pb(type_url = "SignalKeyExchange")]
pub struct SignalKeyExchange {
    #[pb(name = "public_key")]
    pub public_key: Vec<u8>,
    #[pb(name = "ephemeral_key")]
    pub ephemeral_key: Vec<u8>,
    #[pb(name = "timestamp")]
    pub timestamp: Timestamp,
}