//! Core domain types, error taxonomy, configuration, redaction, and port traits
//! for APIResilience-X.

pub mod config;
pub mod error;
pub mod json_depth;
pub mod models;
pub mod ports;
pub mod redaction;

pub use config::{ArxConfig, LogFormat};
pub use error::{ArxError, ArxResult};
pub use json_depth::{check_json_depth, parse_json_bounded};
pub use models::*;
pub use ports::*;
pub use redaction::RedactedString;

/// Generate a collision-resistant RFC 4122 UUID v4 string using OS CSPRNG (`/dev/urandom`),
/// falling back to PID + atomic sequence + nanosecond clock if `/dev/urandom` is unavailable.
pub fn new_uuid_v4() -> String {
    use std::io::Read;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static FALLBACK_SEQ: AtomicU64 = AtomicU64::new(1);
    let mut bytes = [0u8; 16];
    let ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !ok {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = u64::from(std::process::id());
        let seq = FALLBACK_SEQ.fetch_add(1, Ordering::Relaxed);
        let hi = (nanos as u64) ^ pid.rotate_left(17);
        let lo = ((nanos >> 64) as u64) ^ seq.rotate_left(31);
        bytes[..8].copy_from_slice(&hi.to_le_bytes());
        bytes[8..].copy_from_slice(&lo.to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}
