//! Tamper-evident, hash-chained append-only JSONL audit log.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sha2::{Digest, Sha256};

use arx_core::{
    redaction::redact_json_secrets, ArxError, ArxResult, AuditEntry, AuditEntryInput, AuditSink,
    Clock, SystemClock,
};

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

struct AuditState {
    seq_no: u64,
    prev_hash: String,
    seen_outbox: HashMap<String, AuditEntry>,
}

/// Append-only SHA-256 hash-chained JSONL audit sink.
pub struct JsonlAuditSink {
    path: PathBuf,
    state: Mutex<AuditState>,
}

impl JsonlAuditSink {
    /// Open or create an audit JSONL file, resuming from its last valid entry hash.
    pub fn open(path: &Path) -> ArxResult<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    ArxError::Audit(format!("failed to create audit directory: {e}"))
                })?;
            }
        }

        let (seq_no, prev_hash, seen_outbox) = if path.exists() {
            Self::read_tail_state(path)?
        } else {
            (0, GENESIS_HASH.to_string(), HashMap::new())
        };

        Ok(Self {
            path: path.to_path_buf(),
            state: Mutex::new(AuditState {
                seq_no,
                prev_hash,
                seen_outbox,
            }),
        })
    }

    fn read_tail_state(path: &Path) -> ArxResult<(u64, String, HashMap<String, AuditEntry>)> {
        let file = File::open(path)
            .map_err(|e| ArxError::Audit(format!("failed to open audit file: {e}")))?;
        let reader = BufReader::new(file);
        let mut expected_prev = GENESIS_HASH.to_string();
        let mut last_seq = 0u64;
        let mut seen_outbox = HashMap::new();

        for (idx, line_res) in reader.lines().enumerate() {
            let line = line_res.map_err(|e| {
                ArxError::Audit(format!("failed to read audit line {}: {e}", idx + 1))
            })?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: AuditEntry = serde_json::from_str(&line).map_err(|e| {
                ArxError::Audit(format!("corrupt audit entry at line {}: {e}", idx + 1))
            })?;
            if entry.prev_hash != expected_prev {
                return Err(ArxError::Audit(format!(
                    "audit hash chain broken at seq_no {}",
                    entry.seq_no
                )));
            }
            let recomputed = compute_entry_hash(
                entry.seq_no,
                entry.timestamp_utc_ms,
                &entry.actor,
                &entry.action,
                &entry.resource_id,
                &entry.prev_hash,
                &entry.payload,
            )?;
            if entry.entry_hash != recomputed {
                return Err(ArxError::Audit(format!(
                    "audit entry hash mismatch at seq_no {}",
                    entry.seq_no
                )));
            }
            expected_prev = entry.entry_hash.clone();
            last_seq = entry.seq_no;
            if let Some(obx_id) = entry.payload.get("_outbox_id").and_then(|v| v.as_str()) {
                seen_outbox.insert(obx_id.to_string(), entry);
            }
        }

        Ok((last_seq, expected_prev, seen_outbox))
    }

    /// Verify the entire audit log hash chain from genesis to tip.
    pub fn verify_chain(&self) -> ArxResult<u64> {
        let (seq, _, _) = Self::read_tail_state(&self.path)?;
        Ok(seq)
    }

    /// Read up to `limit` most recent hash-chained entries from the audit log (newest first).
    pub fn read_entries(&self, limit: usize) -> ArxResult<Vec<AuditEntry>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(&self.path)
            .map_err(|e| ArxError::Audit(format!("failed to open audit file: {e}")))?;
        let reader = BufReader::new(file);
        let mut entries = Vec::new();
        for line_res in reader.lines() {
            let line =
                line_res.map_err(|e| ArxError::Audit(format!("failed to read audit: {e}")))?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: AuditEntry = serde_json::from_str(&line)
                .map_err(|e| ArxError::Audit(format!("corrupt audit entry: {e}")))?;
            entries.push(entry);
        }
        entries.reverse();
        entries.truncate(limit.min(500));
        Ok(entries)
    }

    fn append_inner(
        &self,
        outbox_id: Option<&str>,
        mut input: AuditEntryInput,
    ) -> ArxResult<AuditEntry> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| ArxError::Audit("audit mutex poisoned".to_string()))?;
        let _file_lock = AuditFileLock::acquire(&self.path)?;

        // Refresh tail from disk so multi-process appends & retries stay hash-chain consistent.
        if self.path.exists() {
            let (disk_seq, disk_prev, disk_seen) = Self::read_tail_state(&self.path)?;
            guard.seq_no = disk_seq;
            guard.prev_hash = disk_prev;
            guard.seen_outbox = disk_seen;
        }

        if let Some(obx_id) = outbox_id {
            if let Some(existing) = guard.seen_outbox.get(obx_id) {
                return Ok(existing.clone());
            }
            if let Some(obj) = input.payload.as_object_mut() {
                obj.insert(
                    "_outbox_id".to_string(),
                    serde_json::Value::String(obx_id.to_string()),
                );
            } else {
                input.payload = serde_json::json!({
                    "_outbox_id": obx_id,
                    "data": input.payload,
                });
            }
        }

        let next_seq = guard.seq_no + 1;
        let ts = SystemClock.now_utc_ms();
        let redacted_payload = redact_json_secrets(&input.payload);
        let entry_hash = compute_entry_hash(
            next_seq,
            ts,
            &input.actor,
            &input.action,
            &input.resource_id,
            &guard.prev_hash,
            &redacted_payload,
        )?;

        let entry = AuditEntry {
            seq_no: next_seq,
            entry_id: format!("aud-{next_seq:08}-{ts}"),
            timestamp_utc_ms: ts,
            actor: input.actor,
            action: input.action,
            resource_id: input.resource_id,
            prev_hash: guard.prev_hash.clone(),
            entry_hash: entry_hash.clone(),
            payload: redacted_payload,
        };

        let mut line = serde_json::to_string(&entry).map_err(|e| ArxError::Audit(e.to_string()))?;
        line.push('\n');

        let mut opts = OpenOptions::new();
        opts.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&self.path)
            .map_err(|e| ArxError::Audit(format!("failed to open audit log for append: {e}")))?;
        file.write_all(line.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| ArxError::Audit(format!("failed to fsync audit log: {e}")))?;

        guard.seq_no = next_seq;
        guard.prev_hash = entry_hash;
        if let Some(obx_id) = outbox_id {
            guard.seen_outbox.insert(obx_id.to_string(), entry.clone());
        }
        Ok(entry)
    }
}

impl AuditSink for JsonlAuditSink {
    fn append(&self, input: AuditEntryInput) -> ArxResult<AuditEntry> {
        self.append_inner(None, input)
    }

    fn append_idempotent(&self, event_id: &str, input: AuditEntryInput) -> ArxResult<AuditEntry> {
        self.append_inner(Some(event_id), input)
    }
}

struct AuditFileLock {
    lock_path: PathBuf,
}

impl AuditFileLock {
    fn acquire(audit_path: &Path) -> ArxResult<Self> {
        let lock_path = audit_path.with_extension("jsonl.lock");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&lock_path)
            {
                Ok(_) => return Ok(Self { lock_path }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if std::time::Instant::now() >= deadline {
                        return Err(ArxError::Audit(
                            "timed out waiting for audit file lock".to_string(),
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(e) => {
                    return Err(ArxError::Audit(format!(
                        "failed to acquire audit file lock: {e}"
                    )));
                }
            }
        }
    }
}

impl Drop for AuditFileLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.lock_path);
    }
}

fn compute_entry_hash(
    seq_no: u64,
    timestamp_utc_ms: i64,
    actor: &str,
    action: &str,
    resource_id: &str,
    prev_hash: &str,
    payload: &serde_json::Value,
) -> ArxResult<String> {
    let payload_str = serde_json::to_string(payload).map_err(|e| ArxError::Audit(e.to_string()))?;
    let mut hasher = Sha256::new();
    hasher.update(seq_no.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(timestamp_utc_ms.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(actor.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(resource_id.as_bytes());
    hasher.update(b"|");
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(payload_str.as_bytes());
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn audit_sink_chains_entries_and_redacts_secrets() {
        let dir = std::env::temp_dir().join(format!("arx_audit_test_{}", std::process::id()));
        let log_path = dir.join("audit.jsonl");
        let _ = std::fs::remove_dir_all(&dir);

        let sink = JsonlAuditSink::open(&log_path).expect("open audit sink");
        let e1 = sink
            .append(AuditEntryInput {
                actor: "arx-cli".to_string(),
                action: "STARTUP".to_string(),
                resource_id: "system".to_string(),
                payload: json!({"api_key": "secret_123", "ok": true}),
            })
            .expect("append 1");
        let e2 = sink
            .append(AuditEntryInput {
                actor: "arx-cli".to_string(),
                action: "MIGRATION".to_string(),
                resource_id: "db".to_string(),
                payload: json!({"applied": 1}),
            })
            .expect("append 2");

        assert_eq!(e1.seq_no, 1);
        assert_eq!(e2.seq_no, 2);
        assert_eq!(e2.prev_hash, e1.entry_hash);
        assert_eq!(e1.payload["api_key"], "[REDACTED]");
        assert_eq!(sink.verify_chain().expect("verify chain"), 2);

        // Tamper with the log and verify fail-closed detection.
        let tampered = std::fs::read_to_string(&log_path)
            .expect("read log")
            .replace("STARTUP", "TAMPERED");
        std::fs::write(&log_path, tampered).expect("write tampered");
        assert!(matches!(sink.verify_chain(), Err(ArxError::Audit(_))));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
