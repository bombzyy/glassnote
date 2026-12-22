//! Verified in-app updater helper for Glassnote Windows releases.
//! Strictly restricts downloads to `https://github.com/bombzyy/glassnote/releases/download/.../*-setup.exe`.

use crate::models::GlassnoteError;
use futures_util::StreamExt;
use reqwest::Client;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use url::Url;

const ALLOWED_HOST: &str = "github.com";
const ALLOWED_PREFIX: &str = "/bombzyy/glassnote/releases/download/";
const MIN_INSTALLER_BYTES: u64 = 1_000_000;

/// Validates that an update download URL belongs strictly to `bombzyy/glassnote`
/// GitHub Releases and points to an NSIS `*-setup.exe` installer.
pub fn validate_update_url(raw: &str) -> Result<Url, GlassnoteError> {
    let parsed = Url::parse(raw.trim())?;
    if parsed.scheme() != "https" {
        return Err(GlassnoteError::BlockedUrl("update URL must use https".into()));
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if host != ALLOWED_HOST {
        return Err(GlassnoteError::BlockedUrl(format!("disallowed update host: {}", host)));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(GlassnoteError::BlockedUrl("credentials disallowed in update URL".into()));
    }
    let path = parsed.path();
    if !path.starts_with(ALLOWED_PREFIX) || !path.to_ascii_lowercase().ends_with("-setup.exe") {
        return Err(GlassnoteError::BlockedUrl(
            "update URL must point to a bombzyy/glassnote *-setup.exe release asset".into(),
        ));
    }
    Ok(parsed)
}

/// Sanitizes the installer filename to a safe single-segment `*-setup.exe` basename.
pub fn sanitize_installer_name(raw: &str) -> Result<String, GlassnoteError> {
    let name = Path::new(raw.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if name.is_empty()
        || name.len() > 120
        || !name.to_ascii_lowercase().ends_with("-setup.exe")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
    {
        return Err(GlassnoteError::BadRequest("invalid installer filename".into()));
    }
    Ok(name.to_string())
}

/// Streams a verified Glassnote setup installer to `dest_dir` with progress callbacks `(0.0..=1.0)`.
pub async fn download_verified_setup<F>(
    stream_http: &Client,
    raw_url: &str,
    file_name: &str,
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<PathBuf, GlassnoteError>
where
    F: FnMut(f64) + Send,
{
    let safe_url = validate_update_url(raw_url)?;
    let safe_name = sanitize_installer_name(file_name)?;
    tokio::fs::create_dir_all(dest_dir).await?;

    let final_path = dest_dir.join(&safe_name);
    let part_path = dest_dir.join(format!("{}.part", safe_name));

    let resp = stream_http.get(safe_url).send().await?;
    if !resp.status().is_success() {
        return Err(GlassnoteError::Upstream {
            source_name: "github",
            message: format!("download returned HTTP {}", resp.status()),
        });
    }
    let final_host = resp.url().host_str().unwrap_or("").to_ascii_lowercase();
    if final_host != "github.com"
        && !final_host.ends_with(".githubusercontent.com")
        && !final_host.ends_with("github.com")
    {
        return Err(GlassnoteError::BlockedUrl(format!(
            "unexpected redirect host during update download: {}",
            final_host
        )));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&part_path).await?;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_pct: i32 = -1;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        if total > 0 {
            let frac = (downloaded as f64 / total as f64).clamp(0.0, 1.0);
            let pct = (frac * 100.0).round() as i32;
            if pct != last_pct {
                last_pct = pct;
                on_progress(frac);
            }
        }
    }

    file.flush().await?;
    drop(file);

    if downloaded < MIN_INSTALLER_BYTES {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(GlassnoteError::Upstream {
            source_name: "github",
            message: "downloaded installer was unexpectedly small".into(),
        });
    }

    let _ = tokio::fs::remove_file(&final_path).await;
    tokio::fs::rename(&part_path, &final_path).await?;
    on_progress(1.0);
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_only_glassnote_setup_urls() {
        assert!(validate_update_url(
            "https://github.com/bombzyy/glassnote/releases/download/v3.1.0/Glassnote_3.1.0_x64-setup.exe"
        )
        .is_ok());
        assert!(validate_update_url(
            "https://github.com/volodya-rua/NetherFlow/releases/download/v1.0.0/NetherFlow-setup.exe"
        )
        .is_err());
        assert!(validate_update_url(
            "https://github.com/bombzyy/glassnote/releases/download/v3.1.0/glassnote-desktop.exe"
        )
        .is_err());
        assert!(validate_update_url(
            "http://github.com/bombzyy/glassnote/releases/download/v3.1.0/Glassnote_3.1.0_x64-setup.exe"
        )
        .is_err());
        assert!(validate_update_url("https://evil.example/Glassnote_3.1.0_x64-setup.exe").is_err());
    }

    #[test]
    fn sanitizes_installer_filenames() {
        assert_eq!(
            sanitize_installer_name("Glassnote_3.1.0_x64-setup.exe").unwrap(),
            "Glassnote_3.1.0_x64-setup.exe"
        );
        assert!(sanitize_installer_name("not-an-installer.exe").is_err());
        assert!(sanitize_installer_name("Glassnote_3.1.0;evil-setup.exe").is_err());
        assert_eq!(
            sanitize_installer_name("../Glassnote_3.1.0_x64-setup.exe").unwrap(),
            "Glassnote_3.1.0_x64-setup.exe"
        );
    }
}
