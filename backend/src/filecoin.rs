use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    method: String,
    params: serde_json::Value,
    id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct JsonRpcResponse<T> {
    jsonrpc: String,
    result: Option<T>,
    error: Option<JsonRpcError>,
    id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct JsonRpcError {
    code: i32,
    message: String,
}

#[derive(Clone)]
pub struct FilecoinClient {
    client: Client,
    api_url: String,
    auth_token: String,
}

impl FilecoinClient {
    pub fn new() -> Self {
        let api_url = env::var("LOTUS_API_URL").unwrap_or_else(|_| "http://localhost:1234/rpc/v0".to_string());
        let auth_token = env::var("LOTUS_AUTH_TOKEN").unwrap_or_default();
        Self {
            client: Client::new(),
            api_url,
            auth_token,
        }
    }

    pub async fn create_storage_deal(&self, data_cid: &str, file_size: u64) -> Result<String, String> {
        log::info!("Creating storage deal for CID: {}", data_cid);
        
        let mock_deal_id = format!("bafy2bzace{}", Uuid::new_v4().to_string().replace("-", ""));
        
        log::info!("Created mock deal ID: {}", mock_deal_id);
        Ok(mock_deal_id)
    }

    pub async fn create_multiple_deals(
        &self,
        data_cid: &str,
        file_size: u64,
        count: usize,
    ) -> Result<Vec<String>, String> {
        log::info!("Creating {} storage deals for CID: {}", count, data_cid);
        
        let mut deal_ids = Vec::new();
        
        for i in 0..count {
            let deal_id = self.create_storage_deal(data_cid, file_size).await?;
            log::info!("Created deal {} of {}: {}", i + 1, count, deal_id);
            deal_ids.push(deal_id);
        }
        
        Ok(deal_ids)
    }

    pub async fn create_redundant_deals(
        &self,
        cid: &str,
        file_size: u64,
        replica_index: usize,
    ) -> Result<String, String> {
        log::info!("Creating storage deal for replica {} CID: {}", replica_index, cid);
        
        let mock_deal_id = format!("bafy2bzacer{}", Uuid::new_v4().to_string().replace("-", ""));
        
        log::info!("Created replica {} deal ID: {}", replica_index, mock_deal_id);
        Ok(mock_deal_id)
    }

    pub async fn get_deal_status(&self, deal_id: &str) -> Result<(String, String), String> {
        log::info!("Checking deal status for: {}", deal_id);
        
        let statuses = vec![
            ("pending", "Deal is being prepared"),
            ("published", "Deal published to chain"),
            ("active", "Deal is active on chain"),
        ];
        
        let idx = (deal_id.len() % 3);
        let (status, message) = statuses[idx].clone();
        
        Ok((status.to_string(), message.to_string()))
    }

    async fn rpc_call<T: for<'de> Deserialize<'de>>(
        &self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<T, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: method.to_string(),
            params,
            id: 1,
        };

        let mut request_builder = self.client.post(&self.api_url).json(&request);
        
        if !self.auth_token.is_empty() {
            request_builder = request_builder.header("Authorization", format!("Bearer {}", self.auth_token));
        }

        let response = request_builder
            .send()
            .await
            .map_err(|e| format!("RPC request failed: {}", e))?;

        let rpc_response: JsonRpcResponse<T> = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse RPC response: {}", e))?;

        if let Some(error) = rpc_response.error {
            return Err(format!("RPC error: {} (code: {})", error.message, error.code));
        }

        rpc_response.result.ok_or_else(|| "No result in RPC response".to_string())
    }
}

impl Default for FilecoinClient {
    fn default() -> Self {
        Self::new()
    }
}
