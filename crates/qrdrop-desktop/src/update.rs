use std::time::Duration;

use semver::Version;
use serde::Deserialize;

const RELEASES_API: &str = "https://api.github.com/repos/truongminhkhanng/QRDrop/releases?per_page=30";
const RELEASE_TAGS: &str = "https://github.com/truongminhkhanng/QRDrop/releases/tag/";
const RESPONSE_LIMIT: usize = 1024 * 1024;

fn installer_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("QRDrop-Windows-x64.exe"),
        ("windows", "aarch64") => Some("QRDrop-Windows-arm64.exe"),
        ("macos", "aarch64") => Some("QRDrop-macOS-arm64.dmg"),
        ("linux", "x86_64") => Some("QRDrop-Ubuntu-amd64.deb"),
        _ => None,
    }
}

pub struct Available {
    pub version: Version,
    pub release_url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

pub async fn check() -> Result<Option<Available>, ()> {
    let Some(installer) = installer_for(std::env::consts::OS, std::env::consts::ARCH) else {
        return Ok(None);
    };
    let installed = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| ())?;
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("QRDrop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| ())?;
    let mut response = client
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send().await.map_err(|_| ())?
        .error_for_status().map_err(|_| ())?;
    let mut body = Vec::new();
    while let Some(bytes) = response.chunk().await.map_err(|_| ())? {
        if bytes.len() > RESPONSE_LIMIT - body.len() {
            return Err(());
        }
        body.extend_from_slice(&bytes);
    }
    let releases: Vec<Release> = serde_json::from_slice(&body).map_err(|_| ())?;
    Ok(find_update(releases, &installed, installer))
}

fn find_update(releases: Vec<Release>, installed: &Version, installer: &str) -> Option<Available> {
    // Published installers from before the name change still use the old prefix.
    let legacy_installer = installer.replacen("QRDrop-", "QRDrop-V2-", 1);
    releases
        .into_iter()
        .filter(|release| {
            !release.draft
                && (!release.prerelease || !installed.pre.is_empty())
                && release.assets.iter().any(|asset| asset.name == installer || asset.name == legacy_installer)
        })
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix("qrdrop-v")?).ok()?;
            if version.major != 2 || version.cmp_precedence(installed).is_le()
                || (!version.pre.is_empty() && installed.pre.is_empty())
            {
                return None;
            }
            Some(Available {
                release_url: format!("{RELEASE_TAGS}qrdrop-v{version}"),
                version,
            })
        })
        .max_by(|left, right| left.version.cmp_precedence(&right.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, asset: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset { name: asset.into() }],
        }
    }

    #[test]
    fn windows_arm64_requires_its_own_release_asset() {
        let installed = Version::parse("2.0.0-alpha.1").unwrap();
        let x64 = installer_for("windows", "x86_64").unwrap();
        let arm64 = installer_for("windows", "aarch64").unwrap();
        let tag = "qrdrop-v2.0.0-alpha.2";
        assert!(find_update(vec![release(tag, x64)], &installed, arm64).is_none());
        assert!(find_update(vec![release(tag, "QRDrop-Windows-arm64.exe")], &installed, arm64).is_some());
    }

    #[test]
    fn selects_newer_release_matching_the_platform() {
        let installed = Version::parse("2.0.0").unwrap();
        let installer = "QRDrop-Windows-x64.exe";
        let releases = vec![
            release("qrdrop-v2.0.0", installer),
            release("qrdrop-v2.3.0", "QRDrop-macOS-arm64.dmg"),
            release("qrdrop-v2.2.0-beta.1", installer),
            release("qrdrop-v2.1.0", installer),
        ];
        let chosen = find_update(releases, &installed, installer).unwrap();
        assert_eq!(chosen.version, Version::parse("2.1.0").unwrap());
        assert_eq!(chosen.release_url, format!("{RELEASE_TAGS}qrdrop-v2.1.0"));
    }

    #[test]
    fn recognizes_previously_published_installer_names() {
        let installed = Version::parse("2.0.0").unwrap();
        let release = release("qrdrop-v2.1.0", "QRDrop-V2-Windows-x64.exe");
        assert!(find_update(vec![release], &installed, "QRDrop-Windows-x64.exe").is_some());
    }

    #[test]
    fn test_build_can_upgrade_to_the_corresponding_stable_release() {
        let installed = Version::parse("2.0.0-alpha.0").unwrap();
        let installer = "QRDrop-Ubuntu-amd64.deb";
        let mut draft = release("qrdrop-v2.1.0", installer);
        draft.draft = true;
        let chosen = find_update(
            vec![draft, release("qrdrop-v2.0.0", installer)], &installed, installer,
        ).unwrap();
        assert_eq!(chosen.version, Version::parse("2.0.0").unwrap());
    }
}
