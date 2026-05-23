CREATE TABLE IF NOT EXISTS ipfs_nodes (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(100) NOT NULL,
    api_url VARCHAR(255) NOT NULL UNIQUE,
    gateway_url VARCHAR(255),
    peer_id VARCHAR(255),
    is_active BOOLEAN NOT NULL DEFAULT true,
    priority INTEGER NOT NULL DEFAULT 0,
    region VARCHAR(100),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_heartbeat_at TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS file_replicas (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    file_id UUID NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    node_id UUID REFERENCES ipfs_nodes(id),
    cid VARCHAR(255) NOT NULL,
    deal_id VARCHAR(255),
    deal_status VARCHAR(50) NOT NULL DEFAULT 'pending',
    node_name VARCHAR(100),
    replica_index INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    verified_at TIMESTAMPTZ,
    is_verified BOOLEAN NOT NULL DEFAULT false,
    retry_count INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_file_replicas_file_id ON file_replicas(file_id);
CREATE INDEX IF NOT EXISTS idx_file_replicas_cid ON file_replicas(cid);
CREATE INDEX IF NOT EXISTS idx_file_replicas_deal_id ON file_replicas(deal_id);
CREATE INDEX IF NOT EXISTS idx_file_replicas_deal_status ON file_replicas(deal_status);
CREATE INDEX IF NOT EXISTS idx_ipfs_nodes_active ON ipfs_nodes(is_active);

INSERT INTO ipfs_nodes (name, api_url, gateway_url, region, priority) VALUES
('Node 1 - Local', 'http://localhost:5001', 'http://localhost:8080', 'local', 1),
('Node 2 - Local', 'http://localhost:5002', 'http://localhost:8081', 'local', 2),
('Node 3 - Local', 'http://localhost:5003', 'http://localhost:8082', 'local', 3)
ON CONFLICT (api_url) DO NOTHING;
