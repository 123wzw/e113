<script>
  let file = null;
  let userId = '';
  let uploading = false;
  let uploadResult = null;
  let error = null;
  let files = [];
  let loadingFiles = false;
  let useRedundancy = true;
  let redundancyUploadResult = null;
  let selectedFileId = null;
  let redundancyDetail = null;
  let loadingRedundancy = false;
  let ipfsNodes = [];

  async function loadIpfsNodes() {
    try {
      const response = await fetch('/api/ipfs/nodes');
      ipfsNodes = await response.json();
    } catch (err) {
      console.error('Failed to load IPFS nodes:', err);
    }
  }

  async function handleFileSelect(e) {
    file = e.target.files[0];
  }

  async function uploadFile() {
    if (!file || !userId) {
      error = 'Please enter User ID and select a file';
      return;
    }

    uploading = true;
    error = null;
    uploadResult = null;
    redundancyUploadResult = null;

    const uploadUrl = useRedundancy ? '/api/upload/redundant' : '/api/upload';

    try {
      const formData = new FormData();
      formData.append('user_id', userId);
      formData.append('file', file);

      const response = await fetch(uploadUrl, {
        method: 'POST',
        body: formData
      });

      const result = await response.json();

      if (!response.ok) {
        throw new Error(result.error || 'Upload failed');
      }

      if (useRedundancy) {
        redundancyUploadResult = result;
      } else {
        uploadResult = result;
      }
      await loadFiles();
    } catch (err) {
      error = err.message;
    } finally {
      uploading = false;
    }
  }

  async function loadFiles() {
    loadingFiles = true;
    try {
      const response = await fetch('/api/files');
      files = await response.json();
    } catch (err) {
      console.error('Failed to load files:', err);
    } finally {
      loadingFiles = false;
    }
  }

  async function checkDealStatus(dealId) {
    try {
      const response = await fetch(`/api/deal/${dealId}/status`);
      const result = await response.json();
      alert(`Deal Status: ${result.status}\n${result.message}`);
      await loadFiles();
    } catch (err) {
      alert('Failed to check deal status');
    }
  }

  async function retryDeal(dealId) {
    if (!confirm('Are you sure you want to retry this deal?')) {
      return;
    }
    try {
      const response = await fetch(`/api/deal/${dealId}/retry`, {
        method: 'POST'
      });
      const result = await response.json();
      if (result.success) {
        alert(`Deal retried successfully!\nNew Deal ID: ${result.new_deal_id}\nRetry count: ${result.retry_count}`);
      } else {
        alert(`Failed to retry deal: ${result.message}`);
      }
      await loadFiles();
    } catch (err) {
      alert('Failed to retry deal');
    }
  }

  async function triggerMonitorCheck() {
    try {
      const response = await fetch('/api/monitor/check', {
        method: 'POST'
      });
      const result = await response.json();
      alert(result.message);
      await loadFiles();
    } catch (err) {
      alert('Failed to trigger monitor check');
    }
  }

  async function loadRedundancyDetail(fileId) {
    loadingRedundancy = true;
    redundancyDetail = null;
    selectedFileId = fileId;
    try {
      const response = await fetch(`/api/redundancy/${fileId}`);
      redundancyDetail = await response.json();
    } catch (err) {
      console.error('Failed to load redundancy detail:', err);
    } finally {
      loadingRedundancy = false;
    }
  }

  async function verifyReplicas(fileId) {
    try {
      const response = await fetch(`/api/redundancy/${fileId}/verify`, {
        method: 'POST'
      });
      const result = await response.json();
      alert(result.message);
      await loadRedundancyDetail(fileId);
    } catch (err) {
      alert('Failed to verify replicas');
    }
  }

  function closeRedundancyDetail() {
    redundancyDetail = null;
    selectedFileId = null;
  }

  function formatSize(bytes) {
    if (bytes < 1024) return bytes + ' B';
    if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(2) + ' KB';
    return (bytes / (1024 * 1024)).toFixed(2) + ' MB';
  }

  function formatDate(dateStr) {
    return new Date(dateStr).toLocaleString();
  }

  function getRedundancyLevelClass(level) {
    switch (level) {
      case 'high': return 'redundancy-high';
      case 'medium': return 'redundancy-medium';
      case 'low': return 'redundancy-low';
      default: return 'redundancy-none';
    }
  }

  function getRedundancyLevelText(level) {
    switch (level) {
      case 'high': return '高冗余';
      case 'medium': return '中冗余';
      case 'low': return '低冗余';
      default: return '无冗余';
    }
  }

  loadFiles();
  loadIpfsNodes();
</script>

<div class="container">
  <header class="header">
    <h1>Decentralized File Storage</h1>
    <p class="subtitle">IPFS + Filecoin Storage Gateway</p>
  </header>

  <section class="upload-section">
    <h2>Upload File</h2>
    
    <div class="form-group">
      <label for="userId">User ID:</label>
      <input
        id="userId"
        type="text"
        bind:value={userId}
        placeholder="Enter your user ID"
        disabled={uploading}
      />
    </div>

    <div class="form-group">
      <label for="fileInput">Select File:</label>
      <input
        id="fileInput"
        type="file"
        on:change={handleFileSelect}
        disabled={uploading}
      />
      {#if file}
        <p class="file-info">Selected: {file.name} ({formatSize(file.size)})</p>
      {/if}
    </div>

    <div class="form-group checkbox-group">
      <label>
        <input
          type="checkbox"
          bind:checked={useRedundancy}
          disabled={uploading}
        />
        <span>启用冗余存储（3副本）</span>
      </label>
      {#if useRedundancy}
        <p class="redundancy-hint">文件将存储到 {ipfsNodes.length || 3} 个IPFS节点，并创建 {ipfsNodes.length || 3} 份Filecoin存储订单</p>
      {/if}
    </div>

    <button on:click={uploadFile} disabled={uploading || !file || !userId} class="upload-btn">
      {#if uploading}
        <span class="spinner"></span>
        Uploading...
      {:else if useRedundancy}
        Upload with Redundancy (3x)
      {:else}
        Upload to IPFS + Filecoin
      {/if}
    </button>

    {#if error}
      <div class="error">{error}</div>
    {/if}

    {#if uploadResult}
      <div class="success">
        <h3>Upload Successful!</h3>
        <div class="result-item">
          <strong>File Name:</strong> {uploadResult.file_name}
        </div>
        <div class="result-item">
          <strong>Size:</strong> {formatSize(uploadResult.file_size)}
        </div>
        <div class="result-item">
          <strong>IPFS CID:</strong>
          <code>{uploadResult.cid}</code>
        </div>
        <div class="result-item">
          <strong>Filecoin Deal ID:</strong>
          <code>{uploadResult.deal_id}</code>
        </div>
      </div>
    {/if}

    {#if redundancyUploadResult}
      <div class="success">
        <h3>Redundant Upload Successful!</h3>
        <div class="result-item">
          <strong>File Name:</strong> {redundancyUploadResult.file_name}
        </div>
        <div class="result-item">
          <strong>Size:</strong> {formatSize(redundancyUploadResult.file_size)}
        </div>
        <div class="result-item">
          <strong>Primary CID:</strong>
          <code>{redundancyUploadResult.primary_cid}</code>
        </div>
        <div class="result-item">
          <strong>Redundancy Status:</strong>
          <span class="redundancy-badge {redundancyUploadResult.redundancy_status}">
            {redundancyUploadResult.redundancy_count}/{redundancyUploadResult.required_redundancy} replicas
          </span>
        </div>
        <div class="replicas-list">
          <h4>Replicas:</h4>
          {#each redundancyUploadResult.replicas as replica, index}
            <div class="replica-item">
              <span class="replica-index">{index + 1}</span>
              <span class="replica-node">{replica.node_name}</span>
              <code class="replica-cid">{replica.cid.slice(0, 20)}...</code>
              <span class="status status-pending">pending</span>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </section>

  <section class="files-section">
    <div class="section-header">
      <h2>Uploaded Files</h2>
      <div class="header-buttons">
        <button on:click={loadFiles} disabled={loadingFiles} class="refresh-btn">
          {loadingFiles ? 'Loading...' : 'Refresh'}
        </button>
        <button on:click={triggerMonitorCheck} class="monitor-btn">
          Check Timeouts
        </button>
      </div>
    </div>

    {#if files.length === 0}
      <p class="empty">No files uploaded yet</p>
    {:else}
      <table class="files-table">
        <thead>
          <tr>
            <th>File Name</th>
            <th>Size</th>
            <th>CID</th>
            <th>Deal ID</th>
            <th>Status</th>
            <th>Redundancy</th>
            <th>Retries</th>
            <th>Uploaded</th>
            <th>Actions</th>
          </tr>
        </thead>
        <tbody>
          {#each files as fileItem}
            <tr>
              <td>{fileItem.file_name}</td>
              <td>{formatSize(fileItem.file_size)}</td>
              <td><code class="cid">{fileItem.cid.slice(0, 20)}...</code></td>
              <td>{fileItem.deal_id ? fileItem.deal_id.slice(0, 20) + '...' : '-'}</td>
              <td>
                <span class="status status-{fileItem.deal_status}">
                  {fileItem.deal_status}
                </span>
              </td>
              <td>
                <span class="redundancy-indicator">
                  <span class="redundancy-dot active"></span>
                  <span class="redundancy-dot active"></span>
                  <span class="redundancy-dot"></span>
                </span>
              </td>
              <td>{fileItem.retry_count || 0}</td>
              <td>{formatDate(fileItem.upload_time)}</td>
              <td class="actions-cell">
                {#if fileItem.deal_id}
                  <button on:click={() => checkDealStatus(fileItem.deal_id)} class="action-btn">
                    Check
                  </button>
                  {#if fileItem.deal_status !== 'active' && (fileItem.retry_count || 0) < (fileItem.max_retries || 3)}
                    <button on:click={() => retryDeal(fileItem.deal_id)} class="action-btn retry-btn">
                      Retry
                    </button>
                  {/if}
                {/if}
                <button on:click={() => loadRedundancyDetail(fileItem.id)} class="action-btn info-btn">
                  Detail
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  {#if redundancyDetail || loadingRedundancy}
    <div class="modal-overlay" on:click={closeRedundancyDetail}>
      <div class="modal-content" on:click|stopPropagation>
        <div class="modal-header">
          <h3>Redundancy Status</h3>
          <button on:click={closeRedundancyDetail} class="close-btn">&times;</button>
        </div>
        {#if loadingRedundancy}
          <div class="modal-body loading">Loading...</div>
        {:else if redundancyDetail}
          <div class="modal-body">
            <div class="redundancy-summary">
              <div class="summary-item">
                <span class="label">Redundancy Level:</span>
                <span class="value {getRedundancyLevelClass(redundancyDetail.redundancy_level)}">
                  {getRedundancyLevelText(redundancyDetail.redundancy_level)}
                </span>
              </div>
              <div class="summary-item">
                <span class="label">Verified Replicas:</span>
                <span class="value">{redundancyDetail.verified_replicas}/{redundancyDetail.total_replicas}</span>
              </div>
              <div class="summary-item">
                <span class="label">Active Deals:</span>
                <span class="value">{redundancyDetail.active_deals}</span>
              </div>
            </div>
            
            <div class="replicas-detail">
              <h4>Replica Details</h4>
              <div class="replicas-grid">
                {#each redundancyDetail.replicas as replica}
                  <div class="replica-card">
                    <div class="replica-header">
                      <span class="replica-name">{replica.node_name || 'Unknown Node'}</span>
                      <span class="status status-{replica.deal_status}">{replica.deal_status}</span>
                    </div>
                    <div class="replica-info">
                      <p><strong>CID:</strong> <code>{replica.cid}</code></p>
                      <p><strong>Deal ID:</strong> <code>{replica.deal_id || '-'}</code></p>
                      <p><strong>Verified:</strong> {replica.is_verified ? '✅ Yes' : '❌ No'}</p>
                    </div>
                  </div>
                {/each}
              </div>
            </div>

            <div class="modal-actions">
              <button on:click={() => verifyReplicas(selectedFileId)} class="action-btn verify-btn">
                Verify Replicas
              </button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .container {
    max-width: 1200px;
    margin: 0 auto;
    padding: 2rem;
  }

  .header {
    text-align: center;
    margin-bottom: 3rem;
  }

  .header h1 {
    font-size: 2.5rem;
    color: #2563eb;
    margin-bottom: 0.5rem;
  }

  .subtitle {
    color: #6b7280;
    font-size: 1.1rem;
  }

  .upload-section, .files-section {
    background: white;
    border-radius: 12px;
    padding: 2rem;
    margin-bottom: 2rem;
    box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.1);
  }

  .upload-section h2, .files-section h2 {
    color: #1f2937;
    margin-bottom: 1.5rem;
  }

  .form-group {
    margin-bottom: 1.5rem;
  }

  .form-group label {
    display: block;
    margin-bottom: 0.5rem;
    font-weight: 600;
    color: #374151;
  }

  .form-group input[type="text"],
  .form-group input[type="file"] {
    width: 100%;
    padding: 0.75rem;
    border: 1px solid #d1d5db;
    border-radius: 8px;
    font-size: 1rem;
  }

  .file-info {
    margin-top: 0.5rem;
    color: #6b7280;
    font-size: 0.9rem;
  }

  .upload-btn, .refresh-btn {
    background: #2563eb;
    color: white;
    padding: 0.75rem 1.5rem;
    border: none;
    border-radius: 8px;
    font-size: 1rem;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.2s;
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .upload-btn:hover:not(:disabled),
  .refresh-btn:hover:not(:disabled) {
    background: #1d4ed8;
  }

  .upload-btn:disabled, .refresh-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .refresh-btn {
    margin-bottom: 1rem;
  }

  .spinner {
    width: 16px;
    height: 16px;
    border: 2px solid #ffffff33;
    border-top-color: white;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .error {
    margin-top: 1rem;
    padding: 1rem;
    background: #fee2e2;
    color: #dc2626;
    border-radius: 8px;
  }

  .success {
    margin-top: 1rem;
    padding: 1.5rem;
    background: #dcfce7;
    border-radius: 8px;
  }

  .success h3 {
    color: #166534;
    margin-bottom: 1rem;
  }

  .result-item {
    margin-bottom: 0.5rem;
    color: #166534;
  }

  .result-item code {
    background: rgba(0,0,0,0.1);
    padding: 0.125rem 0.375rem;
    border-radius: 4px;
    font-size: 0.9rem;
  }

  .empty {
    text-align: center;
    color: #6b7280;
    padding: 2rem;
  }

  .files-table {
    width: 100%;
    border-collapse: collapse;
  }

  .files-table th,
  .files-table td {
    padding: 0.75rem;
    text-align: left;
    border-bottom: 1px solid #e5e7eb;
  }

  .files-table th {
    background: #f9fafb;
    font-weight: 600;
    color: #374151;
  }

  .files-table code.cid {
    font-size: 0.8rem;
    color: #2563eb;
  }

  .status {
    padding: 0.25rem 0.75rem;
    border-radius: 9999px;
    font-size: 0.8rem;
    font-weight: 600;
  }

  .status-pending {
    background: #fef3c7;
    color: #92400e;
  }

  .status-published {
    background: #dbeafe;
    color: #1e40af;
  }

  .status-active {
    background: #dcfce7;
    color: #166534;
  }

  .action-btn {
    background: #3b82f6;
    color: white;
    padding: 0.375rem 0.75rem;
    border: none;
    border-radius: 6px;
    font-size: 0.8rem;
    cursor: pointer;
    margin-right: 0.5rem;
  }

  .action-btn:hover {
    background: #2563eb;
  }

  .status-retrying {
    background: #ede9fe;
    color: #5b21b6;
  }

  .status-timedout {
    background: #fee2e2;
    color: #991b1b;
  }

  .status-failed {
    background: #fef2f2;
    color: #b91c1c;
  }

  .status-unknown {
    background: #f3f4f6;
    color: #4b5563;
  }

  .actions-cell {
    white-space: nowrap;
  }

  .retry-btn {
    background: #f59e0b;
  }

  .retry-btn:hover {
    background: #d97706;
  }

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 1.5rem;
  }

  .section-header h2 {
    margin: 0;
  }

  .header-buttons {
    display: flex;
    gap: 0.75rem;
  }

  .monitor-btn {
    background: #8b5cf6;
    color: white;
    padding: 0.5rem 1rem;
    border: none;
    border-radius: 8px;
    font-size: 0.9rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.2s;
  }

  .monitor-btn:hover {
    background: #7c3aed;
  }

  .checkbox-group {
    margin-bottom: 1.5rem;
  }

  .checkbox-group label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-weight: 600;
    color: #374151;
    cursor: pointer;
  }

  .checkbox-group input[type="checkbox"] {
    width: auto;
    transform: scale(1.2);
  }

  .redundancy-hint {
    margin-top: 0.5rem;
    padding-left: 1.75rem;
    color: #6b7280;
    font-size: 0.875rem;
  }

  .redundancy-badge {
    padding: 0.25rem 0.75rem;
    border-radius: 9999px;
    font-size: 0.875rem;
    font-weight: 600;
  }

  .redundancy-badge.full {
    background: #059669;
    color: white;
  }

  .redundancy-badge.partial {
    background: #d97706;
    color: white;
  }

  .redundancy-badge.low {
    background: #dc2626;
    color: white;
  }

  .replicas-list {
    margin-top: 1rem;
    padding-top: 1rem;
    border-top: 1px solid rgba(0,0,0,0.1);
  }

  .replicas-list h4 {
    margin-bottom: 0.75rem;
    color: #166534;
  }

  .replica-item {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.5rem;
    background: rgba(255,255,255,0.5);
    border-radius: 6px;
    margin-bottom: 0.5rem;
  }

  .replica-index {
    background: #059669;
    color: white;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 0.75rem;
    font-weight: bold;
  }

  .replica-node {
    font-weight: 600;
    color: #166534;
  }

  .replica-cid {
    font-size: 0.8rem;
    color: #374151;
    flex: 1;
  }

  .redundancy-indicator {
    display: flex;
    gap: 0.25rem;
  }

  .redundancy-dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #e5e7eb;
    border: 1px solid #d1d5db;
  }

  .redundancy-dot.active {
    background: #10b981;
    border-color: #059669;
  }

  .info-btn {
    background: #6366f1;
  }

  .info-btn:hover {
    background: #4f46e5;
  }

  .modal-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0,0,0,0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
  }

  .modal-content {
    background: white;
    border-radius: 12px;
    max-width: 800px;
    width: 90%;
    max-height: 80vh;
    overflow: auto;
    box-shadow: 0 25px 50px -12px rgba(0,0,0,0.25);
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 1rem 1.5rem;
    border-bottom: 1px solid #e5e7eb;
  }

  .modal-header h3 {
    margin: 0;
    color: #1f2937;
  }

  .close-btn {
    background: none;
    border: none;
    font-size: 1.5rem;
    cursor: pointer;
    color: #6b7280;
    padding: 0.25rem;
  }

  .close-btn:hover {
    color: #374151;
  }

  .modal-body {
    padding: 1.5rem;
  }

  .modal-body.loading {
    text-align: center;
    padding: 3rem;
    color: #6b7280;
  }

  .redundancy-summary {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 1rem;
    margin-bottom: 2rem;
  }

  .summary-item {
    background: #f9fafb;
    padding: 1rem;
    border-radius: 8px;
    text-align: center;
  }

  .summary-item .label {
    display: block;
    color: #6b7280;
    font-size: 0.875rem;
    margin-bottom: 0.5rem;
  }

  .summary-item .value {
    font-size: 1.25rem;
    font-weight: 700;
    color: #1f2937;
  }

  .summary-item .value.redundancy-high {
    color: #059669;
  }

  .summary-item .value.redundancy-medium {
    color: #d97706;
  }

  .summary-item .value.redundancy-low {
    color: #dc2626;
  }

  .summary-item .value.redundancy-none {
    color: #6b7280;
  }

  .replicas-detail h4 {
    margin-bottom: 1rem;
    color: #374151;
  }

  .replicas-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 1rem;
  }

  .replica-card {
    background: #f9fafb;
    border-radius: 8px;
    padding: 1rem;
    border: 1px solid #e5e7eb;
  }

  .replica-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.75rem;
    padding-bottom: 0.75rem;
    border-bottom: 1px solid #e5e7eb;
  }

  .replica-name {
    font-weight: 600;
    color: #374151;
  }

  .replica-info p {
    margin: 0.25rem 0;
    font-size: 0.875rem;
    color: #4b5563;
  }

  .replica-info code {
    font-size: 0.75rem;
    background: #e5e7eb;
    padding: 0.125rem 0.375rem;
    border-radius: 4px;
  }

  .modal-actions {
    margin-top: 1.5rem;
    display: flex;
    justify-content: flex-end;
  }

  .verify-btn {
    background: #10b981;
    padding: 0.5rem 1.5rem;
    font-size: 0.875rem;
  }

  .verify-btn:hover {
    background: #059669;
  }
</style>
