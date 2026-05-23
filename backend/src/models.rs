use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileRecord {
    pub id: Uuid,
    pub user_id: String,
    pub cid: String,
    pub deal_id: Option<String>,
    pub file_name: String,
    pub file_size: i64,
    pub upload_time: DateTime<Utc>,
    pub deal_status: String,
    pub retry_count: i32,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub max_retries: i32,
    pub original_cid: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UploadRequest {
    pub user_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UploadResponse {
    pub cid: String,
    pub deal_id: String,
    pub file_name: String,
    pub file_size: u64,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FileMetadataResponse {
    pub id: Uuid,
    pub user_id: String,
    pub cid: String,
    pub deal_id: Option<String>,
    pub file_name: String,
    pub file_size: i64,
    pub upload_time: DateTime<Utc>,
    pub deal_status: String,
    pub ipfs_gateway_url: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DealStatusResponse {
    pub deal_id: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DealRetryResponse {
    pub success: bool,
    pub message: String,
    pub new_deal_id: Option<String>,
    pub retry_count: i32,
}

pub const DEAL_STATUS_PENDING: &str = "pending";
pub const DEAL_STATUS_PUBLISHED: &str = "published";
pub const DEAL_STATUS_ACTIVE: &str = "active";
pub const DEAL_STATUS_FAILED: &str = "failed";
pub const DEAL_STATUS_TIMEDOUT: &str = "timedout";
pub const DEAL_STATUS_RETRYING: &str = "retrying";

pub const DEAL_TIMEOUT_MINUTES: i64 = 30;
pub const MAX_RETRIES: i32 = 3;
pub const MONITOR_INTERVAL_SECONDS: u64 = 60;

pub const REDUNDANCY_COUNT: usize = 3;
pub const MIN_REDUNDANCY_COUNT: usize = 2;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IpfsNode {
    pub id: Uuid,
    pub name: String,
    pub api_url: String,
    pub gateway_url: Option<String>,
    pub peer_id: Option<String>,
    pub is_active: bool,
    pub priority: i32,
    pub region: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileReplica {
    pub id: Uuid,
    pub file_id: Uuid,
    pub node_id: Option<Uuid>,
    pub cid: String,
    pub deal_id: Option<String>,
    pub deal_status: String,
    pub node_name: Option<String>,
    pub replica_index: i32,
    pub created_at: DateTime<Utc>,
    pub verified_at: Option<DateTime<Utc>>,
    pub is_verified: bool,
    pub retry_count: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RedundantUploadResponse {
    pub primary_cid: String,
    pub file_name: String,
    pub file_size: u64,
    pub replicas: Vec<ReplicaInfo>,
    pub redundancy_status: String,
    pub redundancy_count: usize,
    pub required_redundancy: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReplicaInfo {
    pub node_name: String,
    pub cid: String,
    pub deal_id: String,
    pub deal_status: String,
    pub gateway_url: Option<String>,
    pub is_verified: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RedundancyStatusResponse {
    pub file_id: Uuid,
    pub total_replicas: usize,
    pub verified_replicas: usize,
    pub active_deals: usize,
    pub redundancy_level: String,
    pub replicas: Vec<ReplicaDetail>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReplicaDetail {
    pub id: Uuid,
    pub node_name: Option<String>,
    pub cid: String,
    pub deal_id: Option<String>,
    pub deal_status: String,
    pub is_verified: bool,
    pub created_at: DateTime<Utc>,
    pub gateway_url: Option<String>,
}
