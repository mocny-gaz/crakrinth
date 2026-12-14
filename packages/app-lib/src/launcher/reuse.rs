//! Minecraft files that another launcher on this computer already has.
//!
//! Assets and libraries are named by their content or by a maven path, so the
//! same file sits at the same place in Modrinth App, Prism and the official
//! launcher. Reading it from there costs no download. The hash from the
//! manifest is checked on every file, so a changed or broken file is ignored.

use crate::util::fetch::sha1_async;
use bytes::Bytes;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn roots() -> &'static [PathBuf] {
    static ROOTS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        let mut roots = Vec::new();
        if let Some(data) = dirs::data_dir() {
            roots.push(data.join("ModrinthApp").join("meta"));
            roots.push(data.join("PrismLauncher"));
            #[cfg(target_os = "macos")]
            roots.push(data.join("minecraft"));
            #[cfg(not(target_os = "macos"))]
            if cfg!(windows) {
                roots.push(data.join(".minecraft"));
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join(".minecraft"));
        }
        roots.retain(|root| root.is_dir());
        roots
    })
}

fn safe_relative(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != ".."
                && part != "."
                && !part.contains(['\\', ':', '\0'])
        })
}

/// Where a download would sit under another launcher's folder.
fn relative_path(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    let path = url.path().trim_start_matches('/');
    if !safe_relative(path) {
        return None;
    }
    match url.host_str()? {
        "resources.download.minecraft.net" => {
            Some(format!("assets/objects/{path}"))
        }
        host if host.starts_with("piston-") => None,
        _ if path.ends_with(".jar") && path.matches('/').count() >= 3 => {
            Some(format!("libraries/{path}"))
        }
        _ => None,
    }
}

async fn find_in(roots: &[PathBuf], url: &str, sha1: &str) -> Option<Bytes> {
    let relative = relative_path(url)?;
    for root in roots {
        let path: PathBuf = Path::new(root).join(&relative);
        let Ok(data) = tokio::fs::read(&path).await else {
            continue;
        };
        let data = Bytes::from(data);
        if let Ok(hash) = sha1_async(data.clone()).await
            && hash.eq_ignore_ascii_case(sha1)
        {
            return Some(data);
        }
    }
    None
}

/// The file from another launcher, when one has it and its hash matches.
pub async fn find(url: &str, sha1: &str) -> Option<Bytes> {
    find_in(roots(), url, sha1).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_map_to_the_layout_other_launchers_use() {
        assert_eq!(
            relative_path(
                "https://resources.download.minecraft.net/ab/ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12"
            )
            .as_deref(),
            Some("assets/objects/ab/ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12")
        );
        assert_eq!(
            relative_path(
                "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"
            )
            .as_deref(),
            Some("libraries/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar")
        );
        assert_eq!(
            relative_path(
                "https://piston-data.mojang.com/v1/objects/abc/client.jar"
            ),
            None
        );
        assert_eq!(relative_path("https://example.com/a/b/../c/d.jar"), None);
        assert_eq!(relative_path("https://example.com/readme.txt"), None);
    }

    #[tokio::test]
    async fn a_file_is_used_only_when_its_hash_matches() {
        let root = std::env::temp_dir()
            .join(format!("crakrinth-reuse-{}", std::process::id()));
        let jar = root.join("libraries/org/example/lib/1.0/lib-1.0.jar");
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        std::fs::write(&jar, b"abc").unwrap();

        let url =
            "https://libraries.minecraft.net/org/example/lib/1.0/lib-1.0.jar";
        let roots = [root.clone()];
        let good = "a9993e364706816aba3e25717850c26c9cd0d89d";

        assert_eq!(find_in(&roots, url, good).await.unwrap().as_ref(), b"abc");
        assert_eq!(
            find_in(&roots, url, &good.to_uppercase())
                .await
                .unwrap()
                .as_ref(),
            b"abc"
        );
        assert!(
            find_in(&roots, url, "0000000000000000000000000000000000000000")
                .await
                .is_none()
        );
        assert!(find_in(&[], url, good).await.is_none());

        std::fs::remove_dir_all(&root).unwrap();
    }
}
