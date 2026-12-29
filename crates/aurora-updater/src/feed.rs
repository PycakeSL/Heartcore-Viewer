//! Where the media plugins are downloaded from: Heartcore's own releases on
//! Windows, which hold an unmodified copy of the pack Aurora Viewer built,
//! named by its size and SHA-256 (`media_pack::PACK`), or a test server of
//! this computer. The list of these releases says which versions of the
//! viewer are published (`release`).

use anyhow::{Result, ensure};
use reqwest::{Client, Url};
use std::time::Duration;

/// The list of Heartcore's releases, the newest first.
const RELEASES: &str = "https://api.github.com/repos/PycakeSL/Heartcore-Viewer/releases?per_page=30";
/// Heartcore's releases: only the media plugins' archive is read there,
/// checked against the SHA-256 built in.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
const DOWNLOADS: &str = "https://github.com/PycakeSL/Heartcore-Viewer/releases/download";
/// Aurora Viewer's: no Heartcore is published for these systems, so their
/// packs have no copy of our own yet. They need one before that.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const DOWNLOADS: &str = "https://github.com/Aurora-Viewer/Aurora-Viewer/releases/download";

/// The published packs, or a test server's (its base address).
#[derive(Clone, Default)]
pub struct Source {
    loopback: Option<String>,
}

impl Source {
    /// Test sources are explicit loopback HTTP only; no arbitrary remote override.
    pub fn local(url: &str) -> Result<Self> {
        let url = Url::parse(url)?;
        ensure!(
            url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost")),
            "test source must use loopback HTTP"
        );
        ensure!(
            url.username().is_empty() && url.password().is_none(),
            "credentials in the source's URL"
        );
        Ok(Self {
            loopback: Some(url.into()),
        })
    }

    pub fn validate_url(&self, value: &str) -> Result<()> {
        let url = Url::parse(value)?;
        ensure!(url.username().is_empty() && url.password().is_none(), "credentials in download URL");
        if let Some(base) = &self.loopback {
            ensure!(url.origin() == Url::parse(base)?.origin(), "test asset outside its loopback server");
        } else {
            ensure!(
                url.scheme() == "https"
                    && matches!(
                        url.host_str(),
                        Some("api.github.com" | "github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com")
                    ),
                "untrusted download URL"
            );
        }
        Ok(())
    }

    /// Address of the list of releases (a test server's own address).
    pub fn releases_url(&self) -> Result<Url> {
        Ok(Url::parse(self.loopback.as_deref().unwrap_or(RELEASES))?)
    }

    /// Address of a file of the release `tag` (a test server serves it from
    /// its own origin).
    pub fn asset_url(&self, tag: &str, name: &str) -> Result<String> {
        let path = format!("{tag}/{name}");
        match &self.loopback {
            Some(base) => Ok(Url::parse(base)?.join(&format!("/download/{path}"))?.into()),
            None => Ok(format!("{DOWNLOADS}/{path}")),
        }
    }

    pub fn client(&self) -> Result<Client> {
        let source = self.clone();
        let loopback = self.loopback.is_some();
        // An explicit local source never leaves loopback: the rule never
        // proxies it.
        let client = aurora_proxy::http_client(|builder| {
            builder
                .user_agent(aurora_version::user_agent())
                .https_only(!loopback)
                .connect_timeout(Duration::from_secs(8))
                .read_timeout(Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                    if attempt.previous().len() >= 5 {
                        attempt.error("too many redirects")
                    } else if source.validate_url(attempt.url().as_str()).is_ok() {
                        attempt.follow()
                    } else {
                        attempt.error("untrusted redirect")
                    }
                }))
        })?;
        Ok(client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_external_or_credentialled_assets() {
        let production = Source::default();
        let pack = production.asset_url("media-plugins-1", "pack.zip").expect("address");
        assert!(production.validate_url(&pack).is_ok(), "{pack}");
        let list = production.releases_url().expect("address");
        assert!(production.validate_url(list.as_str()).is_ok(), "{list}");
        for url in [
            "http://github.com/a",
            "https://example.org/a",
            "https://name:password@github.com/a",
            "file:///a",
        ] {
            assert!(production.validate_url(url).is_err());
        }
        let local = Source::local("http://127.0.0.1:8099/releases").expect("loopback");
        assert!(local.validate_url("http://127.0.0.1:8099/package.zip").is_ok());
        assert!(local.validate_url("http://127.0.0.1:8100/package.zip").is_err());
        assert!(Source::local("https://example.org/feed").is_err());
    }
}
