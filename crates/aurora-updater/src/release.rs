//! Whether a newer Heartcore is published: the numbers of the versions on
//! Heartcore's GitHub releases, and nothing else of them. Nothing is
//! downloaded or installed: the notice (`app/new_version.rs`) opens the
//! release's page in the system's browser, at an address made here from the
//! number.

use crate::{feed::Source, media_pack::SYSTEM};
use anyhow::{Context, Result, ensure};

/// The most a list of releases may weigh (thirty of them: a few hundred KB).
const MAX_LIST: usize = 4 * 1024 * 1024;

/// `X.Y.Z`. A version with anything after its three numbers (a beta, a build
/// between two versions) is none of these: it is neither offered nor told of
/// newer ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// The number of a published build (`aurora_version::version`), None for
    /// a build of the sources between two versions, or without a tag.
    pub fn of_build(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit());
            digits.then(|| part.parse::<u32>().ok()).flatten()
        });
        let version = Self(numbers.next()??, numbers.next()??, numbers.next()??);
        (numbers.next().is_none() && version != Self(0, 0, 0)).then_some(version)
    }

    fn of_tag(tag: &str) -> Option<Self> {
        Self::of_build(tag.strip_prefix('v')?)
    }

    /// The page to download it from.
    pub fn page(self) -> String {
        format!("https://github.com/PycakeSL/Heartcore-Viewer/releases/tag/v{self}")
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
}

/// The newest version of a list of releases that has a download for this
/// system: a release still without its files is not offered.
fn newest_of(list: &[u8]) -> Result<Option<Version>> {
    let releases: Vec<Release> = serde_json::from_slice(list).context("list of releases")?;
    Ok(releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let version = Version::of_tag(&r.tag_name)?;
            let file = format!("Heartcore-Viewer-{version}-{SYSTEM}.zip");
            r.assets.iter().any(|a| a.name == file).then_some(version)
        })
        .max())
}

/// Asks the releases once: the newest version, when it is above `current`.
pub async fn newer(source: &Source, current: Version) -> Result<Option<Version>> {
    let mut answer = source
        .client()?
        .get(source.releases_url()?)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?;
    let mut list = Vec::new();
    while let Some(part) = answer.chunk().await? {
        ensure!(list.len() + part.len() <= MAX_LIST, "list of releases too long");
        list.extend_from_slice(&part);
    }
    Ok(newest_of(&list)?.filter(|newest| *newest > current))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::of_build(text).expect("version")
    }

    fn release(tag: &str, files: &[String]) -> serde_json::Value {
        let assets: Vec<_> = files.iter().map(|name| serde_json::json!({ "name": name })).collect();
        serde_json::json!({ "tag_name": tag, "draft": false, "prerelease": true, "assets": assets })
    }

    fn published(number: &str) -> serde_json::Value {
        let zip = format!("Heartcore-Viewer-{number}-{SYSTEM}.zip");
        release(&format!("v{number}"), &[format!("{zip}.sha256"), zip])
    }

    fn newest(releases: Vec<serde_json::Value>) -> Option<Version> {
        newest_of(serde_json::Value::from(releases).to_string().as_bytes()).expect("list")
    }

    #[test]
    fn only_published_builds_have_a_number() {
        assert_eq!(version("0.10.2").to_string(), "0.10.2");
        assert!(version("0.10.0") > version("0.9.9"));
        for text in [
            "0.0.0",
            "0.2.0+3.gabcdef123",
            "0.2.0-beta.1",
            "0.2",
            "0.2.0.1",
            "0.+2.0",
            "0..0",
            "",
            "0.2.99999999999",
        ] {
            assert_eq!(Version::of_build(text), None, "{text}");
        }
    }

    #[test]
    fn the_newest_version_with_its_download_is_the_one() {
        // GitHub's order is not that of the numbers
        let list = vec![published("0.2.1"), published("0.10.0"), published("0.9.0")];
        assert_eq!(newest(list), Some(version("0.10.0")));
        // the web and media support, a beta, a release without its files
        let list = vec![
            release("media-plugins-1", &["Aurora-Media-Plugins-1-windows-x64.zip".into()]),
            published("0.4.0-beta.1"),
            release("v0.5.0", &[]),
            published("0.3.0"),
        ];
        assert_eq!(newest(list), Some(version("0.3.0")));
        assert_eq!(newest(Vec::new()), None);
        assert!(newest_of(b"{\"message\":\"API rate limit exceeded\"}").is_err());
    }

    #[test]
    fn a_draft_is_not_published() {
        let mut draft = published("0.3.0");
        draft["draft"] = true.into();
        assert_eq!(newest(vec![draft]), None);
    }

    #[test]
    fn the_page_is_made_of_the_number_alone() {
        assert_eq!(
            version("0.3.0").page(),
            "https://github.com/PycakeSL/Heartcore-Viewer/releases/tag/v0.3.0"
        );
    }
}
