use crate::models::{FileRecord, FileReplica, IpfsNode, DEAL_STATUS_PENDING, DEAL_STATUS_RETRYING, DEAL_STATUS_TIMEDOUT, MAX_RETRIES, DEAL_TIMEOUT_MINUTES};
use chrono::{Duration, Utc};
use sqlx::{Error, PgPool};
use uuid::Uuid;

pub async fn create_file_record(
    pool: &PgPool,
    user_id: &str,
    cid: &str,
    deal_id: &str,
    file_name: &str,
    file_size: i64,
) -> Result<FileRecord, Error> {
    let record = sqlx::query_as!(
        FileRecord,
        r#"
        INSERT INTO files (user_id, cid, deal_id, file_name, file_size, upload_time, deal_status, retry_count, max_retries)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id, user_id, cid, deal_id, file_name, file_size, upload_time, deal_status, retry_count, last_checked_at, max_retries, original_cid
        "#,
        user_id,
        cid,
        Some(deal_id.to_string()),
        file_name,
        file_size,
        Utc::now(),
        DEAL_STATUS_PENDING,
        0,
        MAX_RETRIES
    )
    .fetch_one(pool)
    .await?;

    Ok(record)
}

pub async fn get_file_by_cid(pool: &PgPool, cid: &str) -> Result<Option<FileRecord>, Error> {
    let record = sqlx::query_as!(
        FileRecord,
        r#"
        SELECT id, user_id, cid, deal_id, file_name, file_size, upload_time, deal_status, retry_count, last_checked_at, max_retries, original_cid
        FROM files
        WHERE cid = $1
        "#,
        cid
    )
    .fetch_optional(pool)
    .await?;

    Ok(record)
}

pub async fn get_file_by_deal_id(pool: &PgPool, deal_id: &str) -> Result<Option<FileRecord>, Error> {
    let record = sqlx::query_as!(
        FileRecord,
        r#"
        SELECT id, user_id, cid, deal_id, file_name, file_size, upload_time, deal_status, retry_count, last_checked_at, max_retries, original_cid
        FROM files
        WHERE deal_id = $1
        "#,
        deal_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(record)
}

pub async fn update_deal_status(pool: &PgPool, deal_id: &str, status: &str) -> Result<(), Error> {
    sqlx::query!(
        r#"
        UPDATE files
        SET deal_status = $1, last_checked_at = $2
        WHERE deal_id = $3
        "#,
        status,
        Utc::now(),
        deal_id
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_deal_with_retry(
    pool: &PgPool,
    old_deal_id: &str,
    new_deal_id: &str,
    new_status: &str,
) -> Result<(), Error> {
    sqlx::query!(
        r#"
        UPDATE files
        SET deal_id = $1, deal_status = $2, retry_count = retry_count + 1, last_checked_at = $3
        WHERE deal_id = $4
        "#,
        Some(new_deal_id.to_string()),
        new_status,
        Utc::now(),
        old_deal_id
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn list_files(pool: &PgPool, limit: i64, offset: i64) -> Result<Vec<FileRecord>, Error> {
    let records = sqlx::query_as!(
        FileRecord,
        r#"
        SELECT id, user_id, cid, deal_id, file_name, file_size, upload_time, deal_status, retry_count, last_checked_at, max_retries, original_cid
        FROM files
        ORDER BY upload_time DESC
        LIMIT $1 OFFSET $2
        "#,
        limit,
        offset
    )
    .fetch_all(pool)
    .await?;

    Ok(records)
}

pub async fn get_timed_out_deals(pool: &PgPool) -> Result<Vec<FileRecord>, Error> {
    let timeout_threshold = Utc::now() - Duration::minutes(DEAL_TIMEOUT_MINUTES);
    
    let records = sqlx::query_as!(
        FileRecord,
        r#"
        SELECT id, user_id, cid, deal_id, file_name, file_size, upload_time, deal_status, retry_count, last_checked_at, max_retries, original_cid
        FROM files
        WHERE deal_status IN ('pending', 'retrying')
          AND (last_checked_at IS NULL OR last_checked_at < $1)
          AND upload_time < $1
          AND retry_count < max_retries
        ORDER BY upload_time ASC
        "#,
        timeout_threshold
    )
    .fetch_all(pool)
    .await?;

    Ok(records)
}

pub async fn mark_deal_as_timedout(pool: &PgPool, deal_id: &str) -> Result<(), Error> {
    sqlx::query!(
        r#"
        UPDATE files
        SET deal_status = $1, last_checked_at = $2
        WHERE deal_id = $3
        "#,
        DEAL_STATUS_TIMEDOUT,
        Utc::now(),
        deal_id
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_last_checked(pool: &PgPool, deal_id: &str) -> Result<(), Error> {
    sqlx::query!(
        r#"
        UPDATE files
        SET last_checked_at = $1
        WHERE deal_id = $2
        "#,
        Utc::now(),
        deal_id
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn increment_retry_count(pool: &PgPool, deal_id: &str) -> Result<i32, Error> {
    let result = sqlx::query!(
        r#"
        UPDATE files
        SET retry_count = retry_count + 1, last_checked_at = $1
        WHERE deal_id = $2
        RETURNING retry_count
        "#,
        Utc::now(),
        deal_id
    )
    .fetch_one(pool)
    .await?;

    Ok(result.retry_count)
}

pub async fn get_active_ipfs_nodes(pool: &PgPool) -> Result<Vec<IpfsNode>, Error> {
    let nodes = sqlx::query_as!(
        IpfsNode,
        r#"
        SELECT id, name, api_url, gateway_url, peer_id, is_active, priority, region, created_at, last_heartbeat_at
        FROM ipfs_nodes
        WHERE is_active = true
        ORDER BY priority ASC
        "#
    )
    .fetch_all(pool)
    .await?;

    Ok(nodes)
}

pub async fn create_file_replica(
    pool: &PgPool,
    file_id: Uuid,
    node_id: Option<Uuid>,
    cid: &str,
    deal_id: &str,
    node_name: &str,
    replica_index: i32,
) -> Result<FileReplica, Error> {
    let replica = sqlx::query_as!(
        FileReplica,
        r#"
        INSERT INTO file_replicas (file_id, node_id, cid, deal_id, deal_status, node_name, replica_index, is_verified)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, file_id, node_id, cid, deal_id, deal_status, node_name, replica_index, created_at, verified_at, is_verified, retry_count
        "#,
        file_id,
        node_id,
        cid,
        Some(deal_id.to_string()),
        DEAL_STATUS_PENDING,
        Some(node_name.to_string()),
        replica_index,
        false
    )
    .fetch_one(pool)
    .await?;

    Ok(replica)
}

pub async fn get_file_replicas(pool: &PgPool, file_id: Uuid) -> Result<Vec<FileReplica>, Error> {
    let replicas = sqlx::query_as!(
        FileReplica,
        r#"
        SELECT id, file_id, node_id, cid, deal_id, deal_status, node_name, replica_index, created_at, verified_at, is_verified, retry_count
        FROM file_replicas
        WHERE file_id = $1
        ORDER BY replica_index ASC
        "#,
        file_id
    )
    .fetch_all(pool)
    .await?;

    Ok(replicas)
}

pub async fn update_replica_deal_status(
    pool: &PgPool,
    replica_id: Uuid,
    status: &str,
) -> Result<(), Error> {
    sqlx::query!(
        r#"
        UPDATE file_replicas
        SET deal_status = $1
        WHERE id = $2
        "#,
        status,
        replica_id
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn verify_replica(
    pool: &PgPool,
    replica_id: Uuid,
) -> Result<(), Error> {
    sqlx::query!(
        r#"
        UPDATE file_replicas
        SET is_verified = true, verified_at = $1
        WHERE id = $2
        "#,
        Utc::now(),
        replica_id
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_replica_by_deal_id(
    pool: &PgPool,
    deal_id: &str,
) -> Result<Option<FileReplica>, Error> {
    let replica = sqlx::query_as!(
        FileReplica,
        r#"
        SELECT id, file_id, node_id, cid, deal_id, deal_status, node_name, replica_index, created_at, verified_at, is_verified, retry_count
        FROM file_replicas
        WHERE deal_id = $1
        "#,
        deal_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(replica)
}

pub async fn get_timed_out_replica_deals(pool: &PgPool) -> Result<Vec<FileReplica>, Error> {
    let timeout_threshold = Utc::now() - Duration::minutes(DEAL_TIMEOUT_MINUTES);
    
    let replicas = sqlx::query_as!(
        FileReplica,
        r#"
        SELECT id, file_id, node_id, cid, deal_id, deal_status, node_name, replica_index, created_at, verified_at, is_verified, retry_count
        FROM file_replicas
        WHERE deal_status IN ('pending', 'retrying')
          AND created_at < $1
          AND retry_count < $2
        ORDER BY created_at ASC
        "#,
        timeout_threshold,
        MAX_RETRIES
    )
    .fetch_all(pool)
    .await?;

    Ok(replicas)
}

