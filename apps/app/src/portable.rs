use std::path::{Path, PathBuf};

fn data_dir_in(exe_dir: &Path) -> Option<PathBuf> {
    exe_dir
        .join("portable")
        .is_file()
        .then(|| exe_dir.join("data"))
}

pub fn data_dir() -> Option<PathBuf> {
    data_dir_in(std::env::current_exe().ok()?.parent()?)
}

pub fn apply() {
    let Some(data) = data_dir() else { return };
    unsafe {
        std::env::set_var("THESEUS_CONFIG_DIR", &data);
        std::env::set_var(
            "THESEUS_DB_BACKUP_DIR",
            data.join("Backups").join("app-db"),
        );
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", data.join("webview"));
    }
}

pub fn window_state_file() -> String {
    const NAME: &str = "app-window-state.json";
    data_dir().map_or_else(
        || NAME.into(),
        |dir| dir.join(NAME).to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_file_switches_to_the_data_folder() {
        let dir = std::env::temp_dir()
            .join(format!("crakrinth-portable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(data_dir_in(&dir), None);
        std::fs::write(dir.join("portable"), b"").unwrap();
        assert_eq!(data_dir_in(&dir), Some(dir.join("data")));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
