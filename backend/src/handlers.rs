use crate::{
    db,
    filecoin::FilecoinClient,
    ipfs::IpfsClient,
    monitor::DealMonitor,
    models::{DealRetryResponse, DealStatusResponse, FileMetadataResponse, UploadResponse},
    redundancy::RedundancyService,
};
use actix_multipart::Multipart;
use actix_web::{web, Error, HttpResponse};
use futures_util::StreamExt;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn upload_file(
    pool: web::Data<PgPool>,
    ipfs_client: web::Data<IpfsClient>,
    filecoin_client: web::Data<FilecoinClient>,
    mut payload: Multipart,
) -> Result<HttpResponse, Error> {
    let mut user_id = String::new();
    let mut file_name = String::new();
    let mut file_data = Vec::new();

    while let Some(item) = payload.next().await {
        let mut field = item?;
        let content_disposition = field.content_disposition();

        let name = content_disposition.get_name().unwrap_or_default();

        if name == "user_id" {
            while let Some(chunk) = field.next().await {
                let data = chunk?;
                user_id.push_str(&String::from_utf8_lossy(&data));
            }
        } else if name == "file" {
            file_name = content_disposition
                .get_filename()
                .unwrap_or("unknown.bin")
                .to_string();

            while let Some(chunk) = field.next().await {
                let data = chunk?;
                file_data.extend_from_slice(&data);
            }
        }
    }

    if user_id.is_empty() {
        return Ok(HttpResponse::BadRequest().json(serde_json::json!({
            "error": "user_id is required"
        })));
    }

    if file_data.is_empty() {
        return Ok(HttpResponse::BadRequest().json(serde_json::json!({
            "error": "No file uploaded"
        })));
    }

    let file_size = file_data.len() as u64;

    let cid = ipfs_client
        .upload_file(file_data)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    let deal_id = filecoin_client
        .create_storage_deal(&cid, file_size)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    db::create_file_record(&pool, &user_id, &cid, &deal_id, &file_name, file_size as i64)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("DB error: {}", e)))?;

    Ok(HttpResponse::Ok().json(UploadResponse {
        cid,
        deal_id,
        file_name,
        file_size,
        status: "success".to_string(),
    }))
}

pub async fn get_file_metadata(
    pool: web::Data<PgPool>,
    ipfs_client: web::Data<IpfsClient>,
    cid: web::Path<String>,
) -> Result<HttpResponse, Error> {
    let record = db::get_file_by_cid(&pool, &cid)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("DB error: {}", e)))?;

    match record {
        Some(record) => {
            let response = FileMetadataResponse {
                id: record.id,
                user_id: record.user_id,
                cid: record.cid.clone(),
                deal_id: record.deal_id,
                file_name: record.file_name,
                file_size: record.file_size,
                upload_time: record.upload_time,
                deal_status: record.deal_status,
                ipfs_gateway_url: ipfs_client.get_gateway_url(&record.cid),
            };
            Ok(HttpResponse::Ok().json(response))
        }
        None => Ok(HttpResponse::NotFound().json(serde_json::json!({
            "error": "File not found"
        }))),
    }
}

pub async fn list_files(
    pool: web::Data<PgPool>,
    query: web::Query<serde_json::Value>,
) -> Result<HttpResponse, Error> {
    let limit = query
        .get("limit")
        .and_then(|v| v.as_i64())
        .unwrap_or(20);
    let offset = query
        .get("offset")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    let files = db::list_files(&pool, limit, offset)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(format!("DB error: {}", e)))?;

    Ok(HttpResponse::Ok().json(files))
}

pub async fn get_deal_status(
    pool: web::Data<PgPool>,
    filecoin_client: web::Data<FilecoinClient>,
    deal_id: web::Path<String>,
) -> Result<HttpResponse, Error> {
    let (status, message) = filecoin_client
        .get_deal_status(&deal_id)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    let _ = db::update_deal_status(&pool, &deal_id, &status).await;

    Ok(HttpResponse::Ok().json(DealStatusResponse {
        deal_id: deal_id.into_inner(),
        status,
        message,
    }))
}

pub async fn retry_deal(
    monitor: web::Data<DealMonitor>,
    deal_id: web::Path<String>,
) -> Result<HttpResponse, Error> {
    let result = monitor
        .force_retry_deal_by_id(&deal_id)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    if result.success {
        Ok(HttpResponse::Ok().json(result))
    } else {
        Ok(HttpResponse::BadRequest().json(result))
    }
}

pub async fn trigger_monitor_check(
    monitor: web::Data<DealMonitor>,
) -> Result<HttpResponse, Error> {
    monitor
        .check_and_retry_timed_out_deals()
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "status": "success",
        "message": "Monitor check triggered successfully"
    })))
}

pub async fn upload_file_redundant(
    redundancy_service: web::Data<RedundancyService>,
    mut payload: Multipart,
) -> Result<HttpResponse, Error> {
    let mut user_id = String::new();
    let mut file_name = String::new();
    let mut file_data = Vec::new();

    while let Some(item) = payload.next().await {
        let mut field = item?;
        let content_disposition = field.content_disposition();
        let name = content_disposition.get_name().unwrap_or_default();

        if name == "user_id" {
            while let Some(chunk) = field.next().await {
                let data = chunk?;
                user_id.push_str(&String::from_utf8_lossy(&data));
            }
        } else if name == "file" {
            file_name = content_disposition
                .get_filename()
                .unwrap_or("unknown.bin")
                .to_string();

            while let Some(chunk) = field.next().await {
                let data = chunk?;
                file_data.extend_from_slice(&data);
            }
        }
    }

    if user_id.is_empty() {
        return Ok(HttpResponse::BadRequest().json(serde_json::json!({
            "error": "user_id is required"
        })));
    }

    if file_data.is_empty() {
        return Ok(HttpResponse::BadRequest().json(serde_json::json!({
            "error": "No file uploaded"
        })));
    }

    let file_size = file_data.len() as u64;

    let result = redundancy_service
        .upload_with_redundancy(&user_id, &file_name, &file_data, file_size)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    Ok(HttpResponse::Ok().json(result))
}

pub async fn get_redundancy_status(
    redundancy_service: web::Data<RedundancyService>,
    file_id: web::Path<String>,
) -> Result<HttpResponse, Error> {
    let file_uuid = Uuid::parse_str(&file_id)
        .map_err(|_| actix_web::error::ErrorBadRequest("Invalid file ID"))?;

    let result = redundancy_service
        .get_redundancy_status(file_uuid)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    Ok(HttpResponse::Ok().json(result))
}

pub async fn verify_replicas(
    redundancy_service: web::Data<RedundancyService>,
    file_id: web::Path<String>,
) -> Result<HttpResponse, Error> {
    let file_uuid = Uuid::parse_str(&file_id)
        .map_err(|_| actix_web::error::ErrorBadRequest("Invalid file ID"))?;

    let (verified, total) = redundancy_service
        .verify_replicas(file_uuid)
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "verified": verified,
        "total": total,
        "message": format!("Verified {}/{} replicas", verified, total)
    })))
}

pub async fn get_ipfs_nodes(
    redundancy_service: web::Data<RedundancyService>,
) -> Result<HttpResponse, Error> {
    let nodes = redundancy_service
        .get_available_nodes()
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    Ok(HttpResponse::Ok().json(nodes))
}
