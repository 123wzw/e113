use crate::{
    db,
    filecoin::FilecoinClient,
    models::{
        DealRetryResponse, DEAL_STATUS_ACTIVE, DEAL_STATUS_PUBLISHED, DEAL_STATUS_RETRYING,
        DEAL_STATUS_TIMEDOUT, MONITOR_INTERVAL_SECONDS,
    },
};
use sqlx::PgPool;
use std::sync::Arc;
use tokio::time::{self, Duration};

#[derive(Clone)]
pub struct DealMonitor {
    pool: PgPool,
    filecoin_client: FilecoinClient,
}

impl DealMonitor {
    pub fn new(pool: PgPool, filecoin_client: FilecoinClient) -> Self {
        Self {
            pool,
            filecoin_client,
        }
    }

    pub async fn start(self) -> Arc<Self> {
        let monitor = Arc::new(self);
        let monitor_clone = monitor.clone();

        tokio::spawn(async move {
            monitor_clone.run_monitor().await;
        });

        monitor
    }

    async fn run_monitor(&self) {
        log::info!("Deal monitor started, checking every {} seconds", MONITOR_INTERVAL_SECONDS);
        
        let mut interval = time::interval(Duration::from_secs(MONITOR_INTERVAL_SECONDS));

        loop {
            interval.tick().await;
            
            if let Err(e) = self.check_and_retry_timed_out_deals().await {
                log::error!("Error in deal monitor cycle: {}", e);
            }
        }
    }

    pub async fn check_and_retry_timed_out_deals(&self) -> Result<(), String> {
        let timed_out_deals = db::get_timed_out_deals(&self.pool)
            .await
            .map_err(|e| format!("Failed to get timed out deals: {}", e))?;

        if timed_out_deals.is_empty() {
            log::debug!("No timed out deals found");
            return Ok(());
        }

        log::info!("Found {} timed out deals to process", timed_out_deals.len());

        for deal in timed_out_deals {
            let deal_id = match &deal.deal_id {
                Some(id) => id.clone(),
                None => continue,
            };

            log::info!("Processing timed out deal: {}", deal_id);

            let (current_status, _) = self.filecoin_client
                .get_deal_status(&deal_id)
                .await
                .unwrap_or_else(|_| ("unknown".to_string(), "Status check failed".to_string()));

            if current_status == DEAL_STATUS_ACTIVE || current_status == DEAL_STATUS_PUBLISHED {
                log::info!("Deal {} is actually in state {}, updating", deal_id, current_status);
                let _ = db::update_deal_status(&self.pool, &deal_id, &current_status).await;
                continue;
            }

            if deal.retry_count >= deal.max_retries {
                log::warn!("Deal {} exceeded max retries ({}), marking as timed out", deal_id, deal.max_retries);
                let _ = db::mark_deal_as_timedout(&self.pool, &deal_id).await;
                continue;
            }

            let retry_result = self.retry_deal(&deal_id, &deal.cid, deal.file_size as u64).await;
            
            match retry_result {
                Ok(resp) => {
                    if resp.success {
                        log::info!(
                            "Successfully retried deal {}. New deal ID: {:?}, Retry count: {}",
                            deal_id,
                            resp.new_deal_id,
                            resp.retry_count
                        );
                    } else {
                        log::error!("Failed to retry deal {}: {}", deal_id, resp.message);
                    }
                }
                Err(e) => {
                    log::error!("Error retrying deal {}: {}", deal_id, e);
                }
            }
        }

        Ok(())
    }

    pub async fn retry_deal(
        &self,
        old_deal_id: &str,
        cid: &str,
        file_size: u64,
    ) -> Result<DealRetryResponse, String> {
        log::info!("Retrying deal for CID: {}", cid);

        let new_deal_id = self.filecoin_client
            .create_storage_deal(cid, file_size)
            .await
            .map_err(|e| format!("Failed to create new storage deal: {}", e))?;

        db::update_deal_with_retry(&self.pool, old_deal_id, &new_deal_id, DEAL_STATUS_RETRYING)
            .await
            .map_err(|e| format!("Failed to update deal in DB: {}", e))?;

        let record = db::get_file_by_deal_id(&self.pool, &new_deal_id)
            .await
            .map_err(|e| format!("Failed to get updated record: {}", e))?;

        let retry_count = record.map(|r| r.retry_count).unwrap_or(1);

        Ok(DealRetryResponse {
            success: true,
            message: "Deal retried successfully".to_string(),
            new_deal_id: Some(new_deal_id),
            retry_count,
        })
    }

    pub async fn force_retry_deal_by_id(
        &self,
        deal_id: &str,
    ) -> Result<DealRetryResponse, String> {
        let record = db::get_file_by_deal_id(&self.pool, deal_id)
            .await
            .map_err(|e| format!("Database error: {}", e))?;

        let record = match record {
            Some(r) => r,
            None => return Ok(DealRetryResponse {
                success: false,
                message: "Deal not found".to_string(),
                new_deal_id: None,
                retry_count: 0,
            }),
        };

        if record.deal_status == DEAL_STATUS_ACTIVE {
            return Ok(DealRetryResponse {
                success: false,
                message: "Deal is already active".to_string(),
                new_deal_id: None,
                retry_count: record.retry_count,
            });
        }

        if record.retry_count >= record.max_retries {
            return Ok(DealRetryResponse {
                success: false,
                message: format!("Max retries ({}) exceeded", record.max_retries),
                new_deal_id: None,
                retry_count: record.retry_count,
            });
        }

        let old_deal_id = record.deal_id.unwrap_or_default();
        self.retry_deal(&old_deal_id, &record.cid, record.file_size as u64).await
    }
}
