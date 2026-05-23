mod db;
mod filecoin;
mod handlers;
mod ipfs;
mod models;
mod monitor;
mod redundancy;

use actix_cors::Cors;
use actix_web::{web, App, HttpServer};
use dotenv::dotenv;
use monitor::DealMonitor;
use redundancy::RedundancyService;
use sqlx::PgPool;
use std::env;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenv().ok();
    env_logger::init();

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let server_addr = env::var("SERVER_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

    let pool = PgPool::connect(&database_url)
        .await
        .expect("Failed to create pool");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run migrations");

    let ipfs_client = ipfs::IpfsClient::new();
    let filecoin_client = filecoin::FilecoinClient::new();

    let redundancy_service = RedundancyService::new(pool.clone(), ipfs_client.clone(), filecoin_client.clone());
    
    if let Err(e) = redundancy_service.initialize_nodes().await {
        log::warn!("Failed to initialize IPFS nodes: {}", e);
    }

    let monitor = DealMonitor::new(pool.clone(), filecoin_client.clone());
    let _monitor_handle = monitor.start().await;

    log::info!("Server starting on http://{}", server_addr);

    HttpServer::new(move || {
        let cors = Cors::permissive();
        let monitor_data = DealMonitor::new(pool.clone(), filecoin_client.clone());
        let redundancy_data = RedundancyService::new(pool.clone(), ipfs_client.clone(), filecoin_client.clone());

        App::new()
            .wrap(cors)
            .app_data(web::Data::new(pool.clone()))
            .app_data(web::Data::new(ipfs_client.clone()))
            .app_data(web::Data::new(filecoin_client.clone()))
            .app_data(web::Data::new(monitor_data))
            .app_data(web::Data::new(redundancy_data))
            .service(
                web::scope("/api")
                    .route("/upload", web::post().to(handlers::upload_file))
                    .route("/upload/redundant", web::post().to(handlers::upload_file_redundant))
                    .route("/file/{cid}", web::get().to(handlers::get_file_metadata))
                    .route("/files", web::get().to(handlers::list_files))
                    .route("/deal/{deal_id}/status", web::get().to(handlers::get_deal_status))
                    .route("/deal/{deal_id}/retry", web::post().to(handlers::retry_deal))
                    .route("/monitor/check", web::post().to(handlers::trigger_monitor_check))
                    .route("/redundancy/{file_id}", web::get().to(handlers::get_redundancy_status))
                    .route("/redundancy/{file_id}/verify", web::post().to(handlers::verify_replicas))
                    .route("/ipfs/nodes", web::get().to(handlers::get_ipfs_nodes)),
            )
    })
    .bind(&server_addr)?
    .run()
    .await
}
