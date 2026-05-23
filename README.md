# Decentralized File Storage Gateway

A decentralized file storage system using IPFS for file storage and Filecoin for long-term storage deals, with a SvelteKit frontend and Rust/Actix backend.

## Architecture

- **Frontend**: SvelteKit - User interface for file upload and status monitoring
- **Backend**: Rust + Actix-web - API server handling IPFS uploads and Filecoin deals
- **Database**: PostgreSQL - Stores file metadata, CIDs, and deal information
- **Storage Layer**: IPFS + Filecoin

## Project Structure

```
e113/
├── backend/              # Rust Actix-web backend
│   ├── src/
│   │   ├── main.rs      # Server entry point
│   │   ├── handlers.rs  # API handlers
│   │   ├── ipfs.rs      # IPFS client
│   │   ├── filecoin.rs  # Filecoin/Lotus client
│   │   ├── db.rs        # Database operations
│   │   └── models.rs    # Data models
│   ├── migrations/      # SQL migrations
│   └── Cargo.toml
├── frontend/            # SvelteKit frontend
│   ├── src/
│   │   └── routes/
│   │       └── +page.svelte  # Main page
│   └── package.json
├── docker-compose.yml   # Infrastructure services
└── README.md
```

## Prerequisites

- Docker & Docker Compose
- Rust 1.70+
- Node.js 18+
- PostgreSQL client (optional)

## Quick Start

### 1. Start Infrastructure Services

```bash
docker-compose up -d
```

This starts:
- PostgreSQL (port 5432)
- IPFS node (ports 5001, 8080)
- Lotus node placeholder (port 1234)

### 2. Start Backend

```bash
cd backend
cargo run
```

The backend will start on `http://localhost:8080`

### 3. Start Frontend

```bash
cd frontend
npm install
npm run dev
```

The frontend will be available at `http://localhost:5173`

## API Endpoints

### Upload File
```
POST /api/upload
Content-Type: multipart/form-data

Form fields:
- user_id: string
- file: binary
```

Response:
```json
{
  "cid": "Qm...",
  "deal_id": "bafy...",
  "file_name": "example.txt",
  "file_size": 1024,
  "status": "success"
}
```

### Get File Metadata
```
GET /api/file/{cid}
```

Response:
```json
{
  "id": "uuid",
  "user_id": "user123",
  "cid": "Qm...",
  "deal_id": "bafy...",
  "file_name": "example.txt",
  "file_size": 1024,
  "upload_time": "2024-01-01T00:00:00Z",
  "deal_status": "active",
  "ipfs_gateway_url": "http://localhost:8080/ipfs/Qm..."
}
```

### List Files
```
GET /api/files?limit=20&offset=0
```

### Check Deal Status
```
GET /api/deal/{deal_id}/status
```

Response:
```json
{
  "deal_id": "bafy...",
  "status": "active",
  "message": "Deal is active on chain"
}
```

## Features

- [x] File upload to IPFS
- [x] Filecoin storage deal creation (mock implementation)
- [x] Deal status monitoring
- [x] PostgreSQL integration with migrations
- [x] CORS support
- [x] File metadata query API
- [x] Responsive web UI
- [ ] Real Filecoin Lotus API integration
- [ ] Deal status auto-refresh
- [ ] User authentication
- [ ] File download from IPFS gateway

## Environment Variables

### Backend (`backend/.env`)

```
DATABASE_URL=postgres://ipfs_user:ipfs_password@localhost:5432/ipfs_storage
IPFS_API_URL=http://localhost:5001
LOTUS_API_URL=http://localhost:1234/rpc/v0
LOTUS_AUTH_TOKEN=your-lotus-auth-token
SERVER_ADDR=127.0.0.1:8080
```

## Database Schema

### files table

| Column           | Type         | Description                              |
|------------------|--------------|------------------------------------------|
| id               | UUID         | Primary key                              |
| user_id          | VARCHAR(255) | User identifier                          |
| cid              | VARCHAR(255) | IPFS Content ID (unique)                 |
| deal_id          | VARCHAR(255) | Filecoin deal ID                         |
| file_name        | VARCHAR(255) | Original file name                       |
| file_size        | BIGINT       | File size in bytes                       |
| upload_time      | TIMESTAMPTZ  | Upload timestamp                         |
| deal_status      | VARCHAR(50)  | Deal status                              |
| retry_count      | INTEGER      | Number of retry attempts (default: 0)    |
| max_retries      | INTEGER      | Maximum allowed retries (default: 3)     |
| last_checked_at  | TIMESTAMPTZ  | Last status check time                   |
| original_cid     | VARCHAR(255) | Original CID (for tracking retries)     |
| created_at       | TIMESTAMPTZ  | Record creation time                     |
| updated_at       | TIMESTAMPTZ  | Record update time                       |

## Redundant Storage Feature

### Overview

The system supports 3x redundant storage across multiple IPFS nodes with 3 separate Filecoin storage deals for maximum data durability.

### Architecture

```
User File
    ├──→ IPFS Node 1 → Filecoin Deal 1
    ├──→ IPFS Node 2 → Filecoin Deal 2
    └──→ IPFS Node 3 → Filecoin Deal 3
```

### Database Tables

**ipfs_nodes** - IPFS node configuration
| Column           | Type         | Description                  |
|------------------|--------------|------------------------------|
| id               | UUID         | Node ID                      |
| name             | VARCHAR(100) | Node display name            |
| api_url          | VARCHAR(255) | IPFS API URL                 |
| gateway_url      | VARCHAR(255) | IPFS Gateway URL             |
| peer_id          | VARCHAR(255) | Libp2p peer ID               |
| is_active        | BOOLEAN      | Node active status           |
| priority         | INTEGER      | Node priority                |
| region           | VARCHAR(100) | Geographic region            |

**file_replicas** - File replica tracking
| Column           | Type         | Description                  |
|------------------|--------------|------------------------------|
| id               | UUID         | Replica ID                   |
| file_id          | UUID         | Reference to files table     |
| node_id          | UUID         | Reference to ipfs_nodes      |
| cid              | VARCHAR(255) | IPFS CID on this node        |
| deal_id          | VARCHAR(255) | Filecoin deal ID for replica |
| deal_status      | VARCHAR(50)  | Deal status                  |
| node_name        | VARCHAR(100) | Node name snapshot           |
| replica_index    | INTEGER      | Replica index (0, 1, 2)      |
| is_verified      | BOOLEAN      | Verified on IPFS network     |

### New API Endpoints

#### Upload with Redundancy
```
POST /api/upload/redundant
Content-Type: multipart/form-data
```

Uploads file to 3 IPFS nodes and creates 3 Filecoin deals.

Response:
```json
{
  "primary_cid": "Qm...",
  "file_name": "example.txt",
  "file_size": 1024,
  "redundancy_status": "full",
  "redundancy_count": 3,
  "required_redundancy": 3,
  "replicas": [
    {
      "node_name": "Node 1 - Local",
      "cid": "Qm...",
      "deal_id": "bafy...",
      "deal_status": "pending",
      "is_verified": false
    }
  ]
}
```

#### Get Redundancy Status
```
GET /api/redundancy/{file_id}
```

Response:
```json
{
  "file_id": "uuid",
  "total_replicas": 3,
  "verified_replicas": 2,
  "active_deals": 3,
  "redundancy_level": "high",
  "replicas": [...]
}
```

#### Verify Replicas
```
POST /api/redundancy/{file_id}/verify
```

Verifies all replicas exist on their respective IPFS nodes.

#### List IPFS Nodes
```
GET /api/ipfs/nodes
```

Returns list of configured IPFS nodes.

### Redundancy Levels

| Level    | Verified Replicas | Color  |
|----------|-------------------|--------|
| high     | 3                 | Green  |
| medium   | 2                 | Amber  |
| low      | 1                 | Red    |
| none     | 0                 | Gray   |

### Configuration

Default redundancy settings (in `backend/src/models.rs`):
```rust
REDUNDANCY_COUNT = 3       // Target replica count
MIN_REDUNDANCY_COUNT = 2   // Minimum acceptable replicas
```

## Development Notes

### Filecoin Integration

The current Filecoin client (`backend/src/filecoin.rs`) uses a mock implementation. To use real Filecoin Lotus API:

1. Configure a running Lotus node
2. Update `LOTUS_API_URL` and `LOTUS_AUTH_TOKEN`
3. Implement the actual RPC calls in `create_storage_deal()` and `get_deal_status()`

### IPFS Configuration

For production deployments:
- Run 3+ dedicated IPFS nodes
- Configure `ipfs swarm connect` between nodes for better connectivity
- Use IPFS Cluster for automated pin management
- Consider dedicated pinning services (Pinata, Web3.Storage, etc.)

### Multi-Node Setup

The docker-compose.yml includes 3 IPFS nodes:
- Node 1: API port 5001, Gateway 8080
- Node 2: API port 5002, Gateway 8081  
- Node 3: API port 5003, Gateway 8082

Node configurations are automatically seeded in the database on first run.

## License

MIT
