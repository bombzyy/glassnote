use crate::models::GlassnoteError;
use std::net::IpAddr;
use url::Url;

/// Validates that an upstream audio stream URL is safe to fetch (HTTPS only, non-private host).
pub fn validate_upstream_url(raw: &str) -> Result<Url, GlassnoteError> {
    let parsed = Url::parse(raw)?;
    if parsed.scheme() != "https" {
        return Err(GlassnoteError::BlockedUrl(format!(
            "only https upstream streams are allowed, got {}",
            parsed.scheme()
        )));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| GlassnoteError::BlockedUrl("missing host".to_string()))?;

    let host_lower = host.to_ascii_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".internal")
    {
        return Err(GlassnoteError::BlockedUrl(format!(
            "blocked local host: {}",
            host
        )));
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_blocked_ip(ip) {
            return Err(GlassnoteError::BlockedUrl(format!(
                "blocked private/loopback IP: {}",
                ip
            )));
        }
    }

    Ok(parsed)
}

fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || (v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}

/// Sanitizes an optional HTTP Range header so only valid `bytes=...` ranges are forwarded.
pub fn sanitize_range_header(raw: Option<&str>) -> Option<String> {
    let value = raw?.trim();
    if !value.starts_with("bytes=") || value.len() > 64 {
        return None;
    }
    let spec = &value[6..];
    if spec.is_empty()
        || !spec
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c == ',' || c == ' ')
    {
        return None;
    }
    Some(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_safe_upstream_urls() {
        assert!(validate_upstream_url("https://rr1---sn.googlevideo.com/videoplayback").is_ok());
        assert!(validate_upstream_url("http://api.audius.co/v1/tracks/1/stream").is_err());
        assert!(validate_upstream_url("https://127.0.0.1/secret").is_err());
        assert!(validate_upstream_url("https://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_upstream_url("https://localhost:8080/x").is_err());
    }

    #[test]
    fn sanitizes_range_headers() {
        assert_eq!(
            sanitize_range_header(Some("bytes=0-1023")),
            Some("bytes=0-1023".to_string())
        );
        assert_eq!(
            sanitize_range_header(Some("bytes=500-")),
            Some("bytes=500-".to_string())
        );
        assert_eq!(sanitize_range_header(Some("items=0-5")), None);
        assert_eq!(sanitize_range_header(Some("bytes=0\r\nX-Inject: 1")), None);
    }
}
