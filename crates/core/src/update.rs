//! Which release to offer, out of the list GitHub gives, and the check of a downloaded package.
//! Nothing here touches the network.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// Where the releases are published. Every address the app opens or downloads starts with this.
pub const RELEASES: &str = "https://github.com/Retr0dev-jpg/markdown-mkii-rust/releases/";
/// The same releases, as data.
pub const LIST: &str = "https://api.github.com/repos/Retr0dev-jpg/markdown-mkii-rust/releases?per_page=30";

/// No package of the app comes close to this.
const LARGEST: u64 = 500 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Only finished versions.
    Stable,
    /// Trial versions too, like 1.2.0-beta.3.
    Beta,
}

impl Channel {
    /// The choice in the settings. Without one, the channel the installed version came from.
    pub fn read(setting: &str, installed: &str) -> Channel {
        match setting {
            "stable" => Channel::Stable,
            "beta" => Channel::Beta,
            _ if installed.contains('-') => Channel::Beta,
            _ => Channel::Stable,
        }
    }
}

/// A file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    pub size: u64,
    /// SHA-256 in hexadecimal, when GitHub gives it.
    pub sha256: Option<String>,
}

/// A version newer than the installed one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: String,
    pub beta: bool,
    /// What changed, in Markdown.
    pub notes: String,
    /// The page of the release.
    pub page: String,
    /// The installer or the package for this system.
    pub package: Option<Package>,
    /// The file with the signatures that the updater of Windows checks.
    pub manifest: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// How the release workflow names the files for this system.
pub fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("windows-x64"),
        ("android", "aarch64") => Some("android-arm64"),
        _ => None,
    }
}

/// The newest release of the channel, if it is newer than `installed`. `list` is the answer of [`LIST`].
///
/// The addresses are built from `releases` and the names of the files, never taken from the list.
pub fn newest(list: &str, installed: &str, channel: Channel, platform: Option<&str>, releases: &str) -> Result<Option<Update>> {
    let installed = Version::parse(installed).map_err(|e| Error::Invalid(e.to_string()))?;
    let all: Vec<Release> = serde_json::from_str(list)?;
    let best = all
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            let beta = release.prerelease || !version.pre.is_empty();
            (channel == Channel::Beta || !beta).then_some((version, beta, release))
        })
        .max_by(|a, b| a.0.cmp(&b.0));
    let Some((version, beta, release)) = best.filter(|(version, ..)| *version > installed) else {
        return Ok(None);
    };

    let file = |wanted: &dyn Fn(&str) -> bool| {
        let plain = |name: &str| name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        release.assets.iter().find(|asset| plain(&asset.name) && wanted(&asset.name)).map(|asset| Package {
            url: format!("{releases}download/v{version}/{}", asset.name),
            size: asset.size,
            sha256: asset
                .digest
                .as_deref()
                .and_then(|d| d.strip_prefix("sha256:"))
                .filter(|hex| hex.len() == 64)
                .map(str::to_ascii_lowercase),
        })
    };
    let package = platform.and_then(|system| {
        let kind = if system.starts_with("windows") { ".exe" } else { ".apk" };
        file(&|name| name.contains(&format!("_{system}")) && name.ends_with(kind))
    });
    let manifest = file(&|name| name == "latest.json").map(|found| found.url);
    Ok(Some(Update {
        beta,
        notes: changes(release.body.as_deref().unwrap_or_default()),
        page: format!("{releases}tag/v{version}"),
        version: version.to_string(),
        package,
        manifest,
    }))
}

/// A release lists its files after the changes: inside the app that part says nothing.
fn changes(body: &str) -> String {
    body.replace("\r\n", "\n").split("\n### Files").next().unwrap_or_default().trim().to_owned()
}

/// Writes a download to `file` and keeps it only if it is the package the release described.
pub fn save(mut from: impl Read, package: &Package, file: &Path, mut progress: impl FnMut(u64)) -> Result<()> {
    let limit = if package.size > 0 { package.size } else { LARGEST };
    let mut copy = |out: &mut File| -> Result<bool> {
        let (mut hash, mut done, mut part) = (Sha256::new(), 0u64, vec![0u8; 64 << 10]);
        loop {
            let read = from.read(&mut part).map_err(|e| Error::Network(e.to_string()))?;
            if read == 0 {
                break;
            }
            done += read as u64;
            if done > limit {
                return Ok(false);
            }
            hash.update(&part[..read]);
            out.write_all(&part[..read])?;
            progress(done);
        }
        out.sync_all()?;
        let found: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        Ok((package.size == 0 || done == package.size) && package.sha256.as_ref().is_none_or(|wanted| *wanted == found))
    };
    let good = File::create(file).map_err(Error::from).and_then(|mut out| copy(&mut out));
    if !matches!(good, Ok(true)) {
        let _ = fs::remove_file(file);
    }
    good?.then_some(()).ok_or_else(|| Error::Update("the download is not the package of the release".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://example.org/releases/";

    fn release(tag: &str, flags: &str, files: &[&str]) -> String {
        let assets: Vec<String> =
            files.iter().map(|name| format!(r#"{{"name":"{name}","size":7,"digest":"sha256:{}"}}"#, "AB".repeat(32))).collect();
        format!(
            r#"{{"tag_name":"{tag}",{flags}"body":"- One\r\n- Two\r\n\r\n### Files\r\n\r\n- the rest","assets":[{}]}}"#,
            assets.join(",")
        )
    }

    fn list(releases: &[String]) -> String {
        format!("[{}]", releases.join(","))
    }

    fn version(list: &str, installed: &str, channel: Channel) -> Option<String> {
        newest(list, installed, channel, None, BASE).unwrap().map(|update| update.version)
    }

    #[test]
    fn the_stable_channel_takes_only_finished_versions() {
        let all = list(&[
            release("v0.3.0-beta.1", "", &[]),
            release("v0.2.0", "", &[]),
            release("v0.2.1", r#""prerelease":true,"#, &[]),
            release("v9.0.0", r#""draft":true,"#, &[]),
            release("nightly", "", &[]),
            release("v0.1.0", "", &[]),
        ]);
        assert_eq!(version(&all, "0.1.0", Channel::Stable).as_deref(), Some("0.2.0"));
        assert_eq!(version(&all, "0.2.0", Channel::Stable), None);
        assert_eq!(version(&all, "0.2.0", Channel::Beta).as_deref(), Some("0.3.0-beta.1"));
        // Someone who goes back to the stable channel waits for the next finished version.
        assert_eq!(version(&all, "0.3.0-beta.1", Channel::Stable), None);
    }

    #[test]
    fn trial_versions_come_before_the_finished_one_and_in_order() {
        let all = list(&[release("v1.0.0-beta.9", "", &[]), release("v1.0.0-beta.10", "", &[])]);
        assert_eq!(version(&all, "1.0.0-beta.9", Channel::Beta).as_deref(), Some("1.0.0-beta.10"));
        assert_eq!(version(&all, "1.0.0-beta.10", Channel::Beta), None);
        let all = list(&[release("v1.0.0-beta.10", "", &[]), release("v1.0.0", "", &[])]);
        let found = newest(&all, "1.0.0-beta.10", Channel::Beta, None, BASE).unwrap().unwrap();
        assert_eq!((found.version.as_str(), found.beta), ("1.0.0", false));
    }

    #[test]
    fn the_channel_follows_the_installed_version_until_one_is_chosen() {
        assert_eq!(Channel::read("auto", "1.0.0"), Channel::Stable);
        assert_eq!(Channel::read("auto", "1.0.0-beta.2"), Channel::Beta);
        assert_eq!(Channel::read("beta", "1.0.0"), Channel::Beta);
        assert_eq!(Channel::read("stable", "1.0.0-beta.2"), Channel::Stable);
    }

    #[test]
    fn the_files_are_the_ones_for_this_system_under_the_address_of_the_releases() {
        let files = [
            "markdown-mkii-rust_0.2.0_android-arm64-test.apk",
            "markdown-mkii-rust_0.2.0_windows-x64-setup.exe",
            "latest.json",
            "evil/../_windows-x64-x.exe",
        ];
        let all = list(&[release("v0.2.0", "", &files)]);
        let found = newest(&all, "0.1.0", Channel::Stable, Some("windows-x64"), BASE).unwrap().unwrap();
        let package = found.package.unwrap();
        assert_eq!(package.url, format!("{BASE}download/v0.2.0/{}", files[1]));
        assert_eq!((package.size, package.sha256), (7, Some("ab".repeat(32))));
        assert_eq!(found.manifest, Some(format!("{BASE}download/v0.2.0/latest.json")));
        assert_eq!(found.page, format!("{BASE}tag/v0.2.0"));
        assert_eq!(found.notes, "- One\n- Two");

        let phone = newest(&all, "0.1.0", Channel::Stable, Some("android-arm64"), BASE).unwrap().unwrap();
        assert!(phone.package.unwrap().url.ends_with(".apk"));
        let other = newest(&all, "0.1.0", Channel::Stable, Some("android-x64"), BASE).unwrap().unwrap();
        assert_eq!(other.package, None);
    }

    #[test]
    fn an_answer_that_is_not_a_list_is_an_error() {
        assert!(newest(r#"{"message":"API rate limit exceeded"}"#, "0.1.0", Channel::Stable, None, BASE).is_err());
        assert_eq!(newest("[]", "0.1.0", Channel::Stable, None, BASE).unwrap(), None);
    }

    #[test]
    fn a_download_is_kept_only_when_it_is_the_described_file() {
        let dir = std::env::temp_dir().join(format!("mkii-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("package");
        let data = b"the new version";
        let sha256 = Some(Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        let package = Package { url: String::new(), size: data.len() as u64, sha256 };

        let mut seen = 0;
        save(&data[..], &package, &file, |done| seen = done).unwrap();
        assert_eq!((fs::read(&file).unwrap().as_slice(), seen), (&data[..], data.len() as u64));

        // Cut short, changed or longer than announced: nothing stays on disk.
        let changed = Package { sha256: Some("0".repeat(64)), ..package.clone() };
        for bad in [
            save(&data[..], &changed, &file, |_| ()),
            save(&data[..4], &package, &file, |_| ()),
            save(&b"the new version and more"[..], &package, &file, |_| ()),
        ] {
            assert!(matches!(bad, Err(Error::Update(_))));
        }
        assert!(!file.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
