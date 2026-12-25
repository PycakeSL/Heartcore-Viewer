//! Download an archive, check its size and SHA-256, then extract it into an
//! empty folder. Archive names are validated for Windows even when the tests
//! run elsewhere.

use crate::{Cancel, Failure, Progress, feed::Source};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

/// Limits on what an archive may hold once expanded: a pack weighs some
/// hundreds of MB, never more.
const MAX_ENTRIES: usize = 50_000;
const MAX_EXPANDED: u64 = 4 * 1024 * 1024 * 1024;

/// One archive to download: nothing is kept unless its size and SHA-256 match.
pub(crate) struct Fetch<'a> {
    pub url: &'a str,
    pub size: u64,
    pub sha256: [u8; 32],
}

impl Fetch<'_> {
    pub(crate) async fn to_file(
        &self,
        source: &Source,
        client: &reqwest::Client,
        path: &Path,
        cancel: &Cancel,
        progress: &(impl Fn(Progress) + Send + Sync),
    ) -> std::result::Result<(), Failure> {
        source.validate_url(self.url).map_err(|e| failure(Failure::Network, e))?;
        let mut response = client
            .get(self.url)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| failure(Failure::Network, e.into()))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| failure(Failure::Filesystem, e.into()))?;
        let mut hash = Sha256::new();
        let mut received = 0_u64;
        loop {
            cancel.check().map_err(|_| Failure::Network)?;
            let chunk = tokio::select! {
                chunk = response.chunk() => chunk.map_err(|e| failure(Failure::Network, e.into()))?,
                _ = cancel.cancelled() => return Err(Failure::Network),
            };
            let Some(chunk) = chunk else { break };
            received = received.saturating_add(chunk.len() as u64);
            if received > self.size {
                return Err(Failure::Integrity);
            }
            file.write_all(&chunk).map_err(|e| failure(Failure::Filesystem, e.into()))?;
            hash.update(&chunk);
            progress(Progress {
                received,
                total: self.size,
                preparing: false,
            });
        }
        if received != self.size || hash.finalize().as_slice() != self.sha256 {
            return Err(Failure::Integrity);
        }
        file.sync_all().map_err(|e| failure(Failure::Filesystem, e.into()))?;
        progress(Progress {
            received,
            total: self.size,
            preparing: true,
        });
        Ok(())
    }
}

pub(crate) fn failure(kind: Failure, error: anyhow::Error) -> Failure {
    log::warn!("media plugins {kind:?}: {error:#}");
    kind
}

pub(crate) fn parse_sha256(hex: &str) -> Result<[u8; 32]> {
    ensure!(hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()), "invalid SHA-256");
    let mut hash = [0_u8; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).context("invalid SHA-256")?;
    }
    Ok(hash)
}

fn components(name: &str) -> Result<Vec<&str>> {
    ensure!(
        !name.starts_with('/') && !name.contains('\\') && !name.contains('\0'),
        "unsafe archive path"
    );
    let mut parts = Vec::new();
    for part in name.trim_end_matches('/').split('/') {
        ensure!(
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.ends_with(['.', ' '])
                && !part.contains([':', '<', '>', '"', '|', '?', '*'])
                && !part.chars().any(char::is_control),
            "unsafe Windows path"
        );
        let stem = part.split('.').next().unwrap_or_default().to_ascii_uppercase();
        ensure!(
            !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
                && !(stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && matches!(stem.as_bytes()[3], b'1'..=b'9')),
            "reserved Windows filename"
        );
        parts.push(part);
    }
    Ok(parts)
}

/// Extract an archive whose every entry sits under the folder `prefix` into
/// the new directory `root`, without that folder.
pub(crate) fn unpack_zip(path: &Path, root: &Path, prefix: &str, cancel: &Cancel) -> Result<()> {
    ensure!(!root.exists(), "staging directory already exists");
    let mut zip = zip::ZipArchive::new(File::open(path)?)?;
    ensure!(!zip.is_empty() && zip.len() <= MAX_ENTRIES, "invalid ZIP entry count");
    let mut names = HashSet::new();
    let mut expanded = 0_u64;
    // Validate every entry before any extraction, including case collisions.
    for i in 0..zip.len() {
        cancel.check()?;
        let entry = zip.by_index(i)?;
        let name = entry.name()?;
        let parts = components(&name)?;
        ensure!(
            parts[0] == prefix
                && !entry.is_symlink()
                && entry
                    .unix_mode()
                    .is_none_or(|m| m & 0o170000 == 0 || matches!(m & 0o170000, 0o100000 | 0o040000)),
            "invalid package root or link"
        );
        ensure!(names.insert(name.trim_end_matches('/').to_lowercase()), "duplicate ZIP path");
        expanded = expanded.saturating_add(entry.size());
        ensure!(expanded <= MAX_EXPANDED, "expanded package too large");
    }
    fs::create_dir(root)?;
    for i in 0..zip.len() {
        cancel.check()?;
        let mut entry = zip.by_index(i)?;
        let name = entry.name()?.into_owned();
        let parts = components(&name)?;
        let target = parts.iter().skip(1).fold(root.to_path_buf(), |p, name| p.join(name));
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        ensure!(parts.len() > 1, "package root is a file");
        fs::create_dir_all(target.parent().context("ZIP file parent")?)?;
        let mut out = OpenOptions::new().write(true).create_new(true).open(target)?;
        let mut buffer = [0_u8; 64 * 1024];
        let mut size = 0_u64;
        loop {
            cancel.check()?;
            let n = entry.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            ensure!(size <= entry.size(), "ZIP size mismatch");
            out.write_all(&buffer[..n])?;
        }
        ensure!(size == entry.size(), "truncated ZIP member");
        // Unix: the media plugins' launcher and CEF's host must stay
        // executable; only the permission bits are kept, never setuid
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(mode & 0o755))?;
        }
        out.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_archive_paths() {
        assert!(components("Aurora/assets/character/a.llm").is_ok());
        for value in [
            "../a",
            "/a",
            "C:/a",
            "a/../b",
            "a\\b",
            "a/file:stream",
            "a/NUL.txt",
            "a/COM1",
            "a/../",
            "a/name.",
            "a//b",
        ] {
            assert!(components(value).is_err(), "{value}");
        }
    }
}
