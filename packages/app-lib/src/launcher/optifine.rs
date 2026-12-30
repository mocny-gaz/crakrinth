//! OptiFine for vanilla instances: the jar the user picked sits in the instance folder.

use crate::State;
use crate::util::{fetch, io};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const JAR: &str = "optifine.jar";
const OLD_WRAPPER: &str = "https://libraries.minecraft.net/net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar";

fn failed(reason: impl std::fmt::Display) -> crate::Error {
    crate::ErrorKind::LauncherError(format!(
        "OptiFine could not be set up for this Minecraft version: {reason}"
    ))
    .into()
}

/// Returns the patched OptiFine jar and its launch wrapper, or nothing when the instance has no OptiFine
pub(super) async fn prepare(
    instance_path: &Path,
    client_path: &Path,
    java_path: &str,
) -> crate::Result<Option<[PathBuf; 2]>> {
    let jar = instance_path.join(JAR);
    if !jar.is_file() {
        return Ok(None);
    }
    let folder = instance_path.join(".optifine");
    io::create_dir_all(&folder).await?;
    let patched = folder.join(client_path.file_name().unwrap_or_default());
    let wrapper = folder.join("launchwrapper.jar");

    if !patched.is_file() {
        let partial = folder.join("partial.jar");
        let mut command = tokio::process::Command::new(java_path);
        command
            .arg("-cp")
            .arg(&jar)
            .arg("optifine.Patcher")
            .arg(client_path)
            .arg(&jar)
            .arg(&partial);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let output = command.output().await.map_err(failed)?;
        if !output.status.success() {
            return Err(failed(String::from_utf8_lossy(&output.stderr)));
        }
        io::rename_or_move(&partial, &patched).await?;
    }

    if !wrapper.is_file() {
        let (source, target) = (jar.clone(), wrapper.clone());
        let bundled = tokio::task::spawn_blocking(move || {
            extract_wrapper(&source, &target)
        })
        .await??;
        if !bundled {
            let state = State::get().await?;
            let bytes = fetch::fetch(
                OLD_WRAPPER,
                None,
                None,
                None,
                &state.fetch_semaphore,
                &state.pool,
            )
            .await?;
            io::write(&wrapper, &bytes).await?;
        }
    }

    Ok(Some([patched, wrapper]))
}

/// Writes the wrapper that newer OptiFine jars carry inside, and reports whether there was one
fn extract_wrapper(jar: &Path, target: &Path) -> crate::Result<bool> {
    let file = std::fs::File::open(jar).map_err(failed)?;
    let mut archive = zip::ZipArchive::new(file).map_err(failed)?;
    let mut version = String::new();
    match archive.by_name("launchwrapper-of.txt") {
        Ok(mut entry) => {
            entry.read_to_string(&mut version).map_err(failed)?;
        }
        Err(_) => return Ok(false),
    }
    let mut entry = archive
        .by_name(&format!("launchwrapper-of-{}.jar", version.trim()))
        .map_err(failed)?;
    let mut output = std::fs::File::create(target).map_err(failed)?;
    std::io::copy(&mut entry, &mut output).map_err(failed)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_bundled_wrapper_is_taken_out_of_the_jar() {
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join(JAR);
        let mut writer =
            zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("launchwrapper-of.txt", options).unwrap();
        writer.write_all(b"2.3\n").unwrap();
        writer
            .start_file("launchwrapper-of-2.3.jar", options)
            .unwrap();
        writer.write_all(b"wrapper").unwrap();
        writer.finish().unwrap();

        let target = dir.path().join("out.jar");
        assert!(extract_wrapper(&jar, &target).unwrap());
        assert_eq!(std::fs::read(target).unwrap(), b"wrapper");
    }
}
