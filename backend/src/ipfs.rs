use crate::models::IpfsNode;
use ipfs_api_backend_hyper::{IpfsApi, IpfsClient};
use std::collections::HashMap;
use std::env;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct NodeClient {
    pub node: IpfsNode,
    pub client: IpfsClient,
}

#[derive(Clone)]
pub struct MultiNodeIpfsClient {
    clients: Arc<RwLock<HashMap<String, NodeClient>>>,
    primary_client: IpfsClient,
    primary_gateway: String,
}

impl MultiNodeIpfsClient {
    pub fn new() -> Self {
        let ipfs_url = env::var("IPFS_API_URL").unwrap_or_else(|_| "http://localhost:5001".to_string());
        let gateway_url = env::var("IPFS_GATEWAY_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
        let primary_client = IpfsClient::from_str(&ipfs_url).expect("Invalid IPFS URL");
        
        Self {
            clients: Arc::new(RwLock::new(HashMap::new())),
            primary_client,
            primary_gateway: gateway_url,
        }
    }

    pub async fn add_nodes(&self, nodes: Vec<IpfsNode>) {
        let mut clients = self.clients.write().await;
        
        for node in nodes {
            if let Ok(client) = IpfsClient::from_str(&node.api_url) {
                clients.insert(node.id.to_string(), NodeClient {
                    node: node.clone(),
                    client,
                });
                log::info!("Added IPFS node: {} ({})", node.name, node.api_url);
            }
        }
    }

    pub async fn get_all_clients(&self) -> Vec<NodeClient> {
        let clients = self.clients.read().await;
        clients.values().cloned().collect()
    }

    pub async fn connect_nodes_swarm(&self) -> Result<(), String> {
        let clients = self.clients.read().await;
        let client_list: Vec<&NodeClient> = clients.values().collect();
        
        for i in 0..client_list.len() {
            for j in 0..client_list.len() {
                if i != j {
                    let from_client = &client_list[i];
                    let to_node = &client_list[j].node;
                    
                    if let Some(peer_id) = &to_node.peer_id {
                        let addr = format!("/ip4/127.0.0.1/tcp/4001/p2p/{}", peer_id);
                        let _ = from_client.client.swarm_connect(addr.as_str()).await;
                    }
                }
            }
        }
        
        Ok(())
    }

    pub async fn upload_to_all_nodes(&self, data: &[u8]) -> Vec<(IpfsNode, String)> {
        let clients = self.get_all_clients().await;
        let mut results = Vec::new();
        
        if clients.is_empty() {
            let cid = self.upload_primary(data).await;
            if let Ok(cid) = cid {
                let dummy_node = IpfsNode {
                    id: uuid::Uuid::new_v4(),
                    name: "Primary Node".to_string(),
                    api_url: self.primary_gateway.clone(),
                    gateway_url: Some(self.primary_gateway.clone()),
                    peer_id: None,
                    is_active: true,
                    priority: 0,
                    region: None,
                    created_at: chrono::Utc::now(),
                    last_heartbeat_at: None,
                };
                results.push((dummy_node, cid));
            }
            return results;
        }

        for nc in clients {
            let cursor = std::io::Cursor::new(data.to_vec());
            match nc.client.add(cursor).await {
                Ok(res) => {
                    log::info!("Uploaded to node {}: {}", nc.node.name, res.hash);
                    results.push((nc.node.clone(), res.hash));
                }
                Err(e) => {
                    log::warn!("Failed to upload to node {}: {}", nc.node.name, e);
                }
            }
        }

        results
    }

    pub async fn upload_primary(&self, data: &[u8]) -> Result<String, String> {
        let cursor = std::io::Cursor::new(data.to_vec());
        match self.primary_client.add(cursor).await {
            Ok(res) => Ok(res.hash),
            Err(e) => Err(format!("IPFS upload failed: {}", e)),
        }
    }

    pub async fn verify_file_on_node(&self, node_id: &str, cid: &str) -> bool {
        let clients = self.clients.read().await;
        if let Some(nc) = clients.get(node_id) {
            nc.client.cat(cid).await.is_ok()
        } else {
            false
        }
    }

    pub fn get_gateway_url(&self, cid: &str) -> String {
        format!("{}/ipfs/{}", self.primary_gateway, cid)
    }

    pub fn get_node_gateway_url(&self, node: &IpfsNode, cid: &str) -> String {
        if let Some(gw) = &node.gateway_url {
            format!("{}/ipfs/{}", gw, cid)
        } else {
            self.get_gateway_url(cid)
        }
    }
}

impl Default for MultiNodeIpfsClient {
    fn default() -> Self {
        Self::new()
    }
}

pub type IpfsClient = MultiNodeIpfsClient;
