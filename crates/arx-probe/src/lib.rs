//! Bounded HTTP/TLS probing, SSRF URL/DNS validation, and API Observer for APIResilience-X.

pub mod observer;

pub use observer::ApiObserver;

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use url::{Host, Url};

use arx_core::{
    ArxConfig, ArxError, ArxResult, HttpMethod, HttpTransport, ProbeRequest, ProbeResponse,
};

const DNS_TIMEOUT: Duration = Duration::from_millis(2_000);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(3_000);

/// Validate an outbound URL against scheme, userinfo, and literal SSRF IP policies.
pub fn validate_outbound_url(raw_url: &str, allow_insecure_http_local: bool) -> ArxResult<Url> {
    let parsed = Url::parse(raw_url)
        .map_err(|e| ArxError::Validation(format!("invalid target URL: {e}")))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ArxError::SsrfBlocked(
            "embedded URL credentials are forbidden".to_string(),
        ));
    }

    let is_local_http = allow_insecure_http_local
        && parsed.scheme() == "http"
        && matches!(
            parsed.host_str(),
            Some("127.0.0.1") | Some("localhost") | Some("::1")
        );

    if parsed.scheme() != "https" && !is_local_http {
        return Err(ArxError::SsrfBlocked(format!(
            "disallowed URL scheme '{}': https required",
            parsed.scheme()
        )));
    }

    if let Some(Host::Ipv4(v4)) = parsed.host() {
        if !is_local_http && is_blocked_ip(IpAddr::V4(v4)) {
            return Err(ArxError::SsrfBlocked(format!(
                "blocked non-public IPv4 target {v4}"
            )));
        }
    } else if let Some(Host::Ipv6(v6)) = parsed.host() {
        if !is_local_http && is_blocked_ip(IpAddr::V6(v6)) {
            return Err(ArxError::SsrfBlocked(format!(
                "blocked non-public IPv6 target {v6}"
            )));
        }
    }

    Ok(parsed)
}

/// Returns `true` if `ip` is loopback, private, link-local, benchmarking,
/// CGNAT, or otherwise non-public.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            let is_cgnat = octets[0] == 100 && (octets[1] & 0b1100_0000) == 64;
            let is_benchmark = octets[0] == 198 && (octets[1] == 18 || octets[1] == 19);
            let is_ietf_protocol = octets[0] == 192 && octets[1] == 0 && octets[2] == 0;
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                || is_cgnat
                || is_benchmark
                || is_ietf_protocol
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_blocked_ip(IpAddr::V4(mapped));
            }
            let seg = v6.segments();
            // NAT64 well-known (64:ff9b::/96) and local-use (64:ff9b:1::/48)
            let is_nat64 = seg[0] == 0x0064
                && seg[1] == 0xff9b
                && ((seg[2] == 0 && seg[3] == 0 && seg[4] == 0 && seg[5] == 0) || seg[2] == 0x0001);
            // Discard-Only (100::/64)
            let is_discard = seg[0] == 0x0100 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0;
            // Documentation (2001:db8::/32)
            let is_documentation = seg[0] == 0x2001 && seg[1] == 0x0db8;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80
                || is_nat64
                || is_discard
                || is_documentation
        }
    }
}

/// DNS resolver that validates every resolved IP against [`is_blocked_ip`]
/// before returning [`SocketAddr`]s to `reqwest`, preventing DNS SSRF and
/// DNS rebinding between check and connect.
struct SsrfSafeDnsResolver {
    allow_insecure_http_local: bool,
}

impl Resolve for SsrfSafeDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let allow_local = self.allow_insecure_http_local;
        let host = name.as_str().to_string();
        Box::pin(async move {
            let is_localhost = matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1");
            let lookup =
                tokio::time::timeout(DNS_TIMEOUT, tokio::net::lookup_host((host.as_str(), 0)))
                    .await
                    .map_err(|_| {
                        Box::new(ArxError::Timeout(format!(
                            "DNS resolution timed out for {host}"
                        ))) as Box<dyn std::error::Error + Send + Sync>
                    })?
                    .map_err(|e| {
                        Box::new(ArxError::Network(format!(
                            "DNS resolution failed for {host}: {e}"
                        ))) as Box<dyn std::error::Error + Send + Sync>
                    })?;

            let mut validated = Vec::new();
            for addr in lookup {
                if is_blocked_ip(addr.ip())
                    && !(allow_local && is_localhost && addr.ip().is_loopback())
                {
                    return Err(Box::new(ArxError::SsrfBlocked(format!(
                        "DNS resolved {host} to blocked IP {}",
                        addr.ip()
                    )))
                        as Box<dyn std::error::Error + Send + Sync>);
                }
                validated.push(addr);
            }

            if validated.is_empty() {
                return Err(Box::new(ArxError::Network(format!(
                    "DNS returned no addresses for {host}"
                )))
                    as Box<dyn std::error::Error + Send + Sync>);
            }

            let addrs: Addrs = Box::new(validated.into_iter());
            Ok(addrs)
        })
    }
}

/// Bounded `reqwest` HTTP/TLS transport enforcing timeouts, SSRF-safe DNS
/// resolution, redirect lockdown, and streaming body size limits.
pub struct BoundedHttpClient {
    client: reqwest::Client,
    max_body_bytes: usize,
    allow_insecure_http_local: bool,
}

impl BoundedHttpClient {
    /// Construct a new bounded HTTP client from [`ArxConfig`].
    pub fn from_config(cfg: &ArxConfig) -> ArxResult<Self> {
        let resolver = Arc::new(SsrfSafeDnsResolver {
            allow_insecure_http_local: cfg.allow_insecure_http_local,
        });
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(cfg.http_timeout_ms))
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(Policy::none())
            .dns_resolver(resolver)
            .build()
            .map_err(|e| ArxError::Network(format!("failed to build reqwest client: {e}")))?;

        Ok(Self {
            client,
            max_body_bytes: cfg.max_probe_body_bytes,
            allow_insecure_http_local: cfg.allow_insecure_http_local,
        })
    }
}

#[async_trait::async_trait]
impl HttpTransport for BoundedHttpClient {
    async fn execute(&self, req: ProbeRequest) -> ArxResult<ProbeResponse> {
        let url = validate_outbound_url(&req.url, self.allow_insecure_http_local)?;
        let method = match req.method {
            HttpMethod::Get => reqwest::Method::GET,
            HttpMethod::Post => reqwest::Method::POST,
            HttpMethod::Put => reqwest::Method::PUT,
            HttpMethod::Patch => reqwest::Method::PATCH,
            HttpMethod::Delete => reqwest::Method::DELETE,
            HttpMethod::Head => reqwest::Method::HEAD,
            HttpMethod::Options => reqwest::Method::OPTIONS,
        };

        let mut builder = self.client.request(method, url);
        for (k, v) in &req.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = req.body {
            builder = builder.body(body);
        }

        let start = Instant::now();
        let mut resp = builder.send().await.map_err(|e| {
            if e.is_timeout() {
                ArxError::Timeout(format!("outbound request timed out: {e}"))
            } else {
                ArxError::Network(format!("outbound request failed: {e}"))
            }
        })?;

        if let Some(len) = resp.content_length() {
            if len as usize > self.max_body_bytes {
                return Err(ArxError::PayloadTooLarge(format!(
                    "content-length {len} exceeds limit {}",
                    self.max_body_bytes
                )));
            }
        }

        let status_code = resp.status().as_u16();
        let mut headers = BTreeMap::new();
        for (k, v) in resp.headers() {
            if let Ok(val_str) = v.to_str() {
                headers.insert(k.as_str().to_ascii_lowercase(), val_str.to_string());
            }
        }

        let mut body = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| ArxError::Network(format!("failed reading response chunk: {e}")))?
        {
            if body.len() + chunk.len() > self.max_body_bytes {
                return Err(ArxError::PayloadTooLarge(format!(
                    "response body exceeded {} byte cap",
                    self.max_body_bytes
                )));
            }
            body.extend_from_slice(&chunk);
        }

        Ok(ProbeResponse {
            status_code,
            headers,
            body,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }
}

/// Validate a resolved socket address explicitly (used in tests and connectors).
pub fn validate_resolved_addr(addr: SocketAddr, allow_local: bool) -> ArxResult<()> {
    if is_blocked_ip(addr.ip()) && !(allow_local && addr.ip().is_loopback()) {
        return Err(ArxError::SsrfBlocked(format!(
            "blocked resolved IP {}",
            addr.ip()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn ssrf_blocks_metadata_private_benchmark_and_ipv4_mapped_ips() {
        for bad_url in [
            "https://169.254.169.254/latest/meta-data",
            "https://10.0.0.1/internal",
            "https://198.18.0.1/bench",
            "https://[::ffff:127.0.0.1]/admin",
            "https://user:pass@api.example.com/v1",
            "http://api.example.com/v1",
        ] {
            assert!(
                matches!(
                    validate_outbound_url(bad_url, false),
                    Err(ArxError::SsrfBlocked(_))
                ),
                "expected SSRF block for {bad_url}"
            );
        }
    }

    #[test]
    fn ipv6_special_purpose_and_global_unicast_classification() {
        for blocked in [
            "::1",
            "::",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
            "64:ff9b::1",
            "64:ff9b:1::1",
            "100::1",
            "2001:db8::1",
            "::ffff:10.0.0.1",
        ] {
            let ip: IpAddr = blocked.parse().expect("valid ipv6");
            assert!(is_blocked_ip(ip), "expected {blocked} to be blocked");
        }

        for allowed in ["2606:4700:4700::1111", "2001:4860:4860::8888"] {
            let ip: IpAddr = allowed.parse().expect("valid ipv6");
            assert!(!is_blocked_ip(ip), "expected {allowed} to be allowed");
        }
    }

    #[test]
    fn https_public_url_is_allowed() {
        assert!(validate_outbound_url("https://api.example.com/v1/orders", false).is_ok());
    }

    #[tokio::test]
    async fn dns_resolver_blocks_localhost_in_production_mode() {
        let resolver = SsrfSafeDnsResolver {
            allow_insecure_http_local: false,
        };
        let name = Name::from_str("localhost").expect("valid dns name");
        let res = resolver.resolve(name).await;
        assert!(
            res.is_err(),
            "localhost DNS resolution must be blocked in prod"
        );
    }
}
