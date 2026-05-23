use crate::{
    db,
    filecoin::FilecoinClient,
    ipfs::IpfsClient,
    models::{
        IpfsNode, RedundancyStatusResponse, ReplicaDetail, ReplicaInfo, RedundantUploadResponse,
        DEAL_STATUS_ACTIVE, DEAL_STATUS_PUBLISHED, MIN_REDUNDANCY_COUNT, REDUNDANCY_COUNT,
    },
};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct RedundancyService {
    pool: PgPool,
    ipfs_client: IpfsClient,
    filecoin_client: FilecoinClient,
}

impl RedundancyService {
    pub fn new(pool: PgPool, ipfs_client: IpfsClient, filecoin_client: FilecoinClient) -> Self {
        Self {
            pool,
            ipfs_client,
            filecoin_client,
        }
    }

    pub async fn initialize_nodes(&self) -> Result<(), String> {
        let nodes = db::get_active_ipfs_nodes(&self.pool)
            .await
            .map_err(|e| format!("Failed to get IPFS nodes: {}", e))?;

        self.ipfs_client.add_nodes(nodes).await;
        
        let _ = self.ipfs_client.connect_nodes_swarm().await;

        Ok(())
    }

    pub async fn upload_with_redundancy(
        &self,
        user_id: &str,
        file_name: &str,
        file_data: &[u8],
        file_size: u64,
    ) -> Result<RedundantUploadResponse, String> {
        log::info!("Starting redundant upload for {} ({} bytes)", file_name, file_size);

        let upload_results = self.ipfs_client.upload_to_all_nodes(file_data).await;
        
        if upload_results.is_empty() {
            return Err("Failed to upload to any IPFS node".to_string());
        }

        let primary_cid = upload_results[0].1.clone();

        let primary_deal_id = self.filecoin_client
            .create_storage_deal(&primary_cid, file_size)
            .await
            .map_err(|e| format!("Failed to create primary Filecoin deal: {}", e))?;

        let file_record = db::create_file_record(
            &self.pool,
            user_id,
            &primary_cid,
            &primary_deal_id,
            file_name,
            file_size as i64,
        )
        .await
        .map_err(|e| format!("Failed to create file record: {}", e))?;

        let mut replica_infos = Vec::new();

        for (index, (node, cid)) in upload_results.iter().enumerate() {
            let deal_id = self.filecoin_client
                .create_redundant_deals(cid, file_size, index)
                .await
                .unwrap_or_else(|_| format!("deal_failed_{}", index));

            let _replica = db::create_file_replica(
                &self.pool,
                file_record.id,
                Some(node.id),
                cid,
                &deal_id,
                &node.name,
                index as i32,
            )
            .await;

            replica_infos.push(ReplicaInfo {
                node_name: node.name.clone(),
                cid: cid.clone(),
                deal_id,
                deal_status: "pending".to_string(),
                gateway_url: node.gateway_url.clone(),
                is_verified: false,
            });
        }

        let redundancy_status = if upload_results.len() >= REDUNDANCY_COUNT {
            "full"
        } else if upload_results.len() >= MIN_REDUNDANCY_COUNT {
            "partial"
        } else {
            "low"
        };

        log::info!(
            "Redundant upload complete: {} replicas, status: {}",
            upload_results.len(),
            redundancy_status
        );

        Ok(RedundantUploadResponse {
            primary_cid,
            file_name: file_name.to_string(),
            file_size,
            replicas: replica_infos,
            redundancy_status: redundancy_status.to_string(),
            redundancy_count: upload_results.len(),
            required_redundancy: REDUNDANCY_COUNT,
        })
    }

    pub async fn get_redundancy_status(&self, file_id: Uuid) -> Result<RedundancyStatusResponse, String> {
        let replicas = db::get_file_replicas(&self.pool, file_id)
            .await
            .map_err(|e| format!("Failed to get file replicas: {}", e))?;

        let nodes = db::get_active_ipfs_nodes(&self.pool)
            .await
            .unwrap_or_default();

        let mut replica_details = Vec::new();
        let mut verified_count = 0;
        let mut active_deal_count = 0;

        for replica in &replicas {
            if replica.is_verified {
                verified_count += 1;
            }
            
            if replica.deal_status == DEAL_STATUS_ACTIVE || replica.deal_status == DEAL_STATUS_PUBLISHED {
                active_deal_count += 1;
            }

            let gateway_url = nodes.iter()
                .find(|n| n.id == replica.node_id.unwrap_or_default())
                .and_then(|n| n.gateway_url.clone())
                .or_else(|| Some(self.ipfs_client.get_gateway_url(&replica.cid)));

            replica_details.push(ReplicaDetail {
                id: replica.id,
                node_name: replica.node_name.clone(),
                cid: replica.cid.clone(),
                deal_id: replica.deal_id.clone(),
                deal_status: replica.deal_status.clone(),
                is_verified: replica.is_verified,
                created_at: replica.created_at,
                gateway_url,
            });
        }

        let redundancy_level = if verified_count >= REDUNDANCY_COUNT {
            "high"
        } else if verified_count >= MIN_REDUNDANCY_COUNT {
            "medium"
        } else if verified_count > 0 {
            "low"
        } else {
            "none"
        };

        Ok(RedundancyStatusResponse {
            file_id,
            total_replicas: replicas.len(),
            verified_replicas: verified_count,
            active_deals: active_deal_count,
            redundancy_level: redundancy_level.to_string(),
            replicas: replica_details,
        })
    }

    pub async fn verify_replicas(&self, file_id: Uuid) -> Result<(usize, usize), String> {
        let replicas = db::get_file_replicas(&self.pool, file_id)
            .await
            .map_err(|e| format!("Failed to get file replicas: {}", e))?;

        let mut verified = 0;
        let total = replicas.len();

        for replica in replicas {
            let node_id = replica.node_id.unwrap_or_default().to_string();
            if self.ipfs_client.verify_file_on_node(&node_id, &replica.cid).await {
                db::verify_replica(&self.pool, replica.id)
                    .await
                    .unwrap_or_default();
                verified += 1;
            }
        }

        Ok((verified, total))
    }

    pub async fn get_available_nodes(&self) -> Result<Vec<IpfsNode>, String> {
        db::get_active_ipfs_nodes(&self.pool)
            .await
            .map_err(|e| format!("Failed to get IPFS nodes: {}", e))
    }
}
