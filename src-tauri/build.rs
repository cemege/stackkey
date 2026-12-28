//! Makes the Tauri context, the permissions for our commands and the list of
//! languages.

use std::{env, error::Error, ffi::OsStr, fmt::Write as _, fs, path::Path};

fn main() {
    // The window can call only the commands that a capability file permits. This
    // is applicable only to commands that are in this list.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_state",
        "save_task",
        "run_key",
        "stop_task",
        "pick_path",
        "change_settings",
        "request_lights",
        "read_light_colors",
        "take_setup_request",
        "open_firmware_folder",
        "start_flash",
        "cancel_flash",
        "show_proposals",
        "answer_proposal",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
    {
        println!("cargo::error={error:#}");
    }
    if let Err(error) = list_languages() {
        println!("cargo::error=cannot read the language files: {error}");
    }
}

/// Writes a Rust list with the name and content of each file in `locales`.
/// Thus a new language needs only a new file.
fn list_languages() -> Result<(), Box<dyn Error>> {
    let directory = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("../locales");
    println!("cargo::rerun-if-changed={}", directory.display());
    let mut files = fs::read_dir(&directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.retain(|path| {
        path.extension()
            .is_some_and(|extension| extension == "json")
    });
    files.sort();
    let mut list = String::from("[");
    for path in files {
        println!("cargo::rerun-if-changed={}", path.display());
        let tag = path.file_stem().and_then(OsStr::to_str);
        let (Some(tag), Some(path)) = (tag, path.to_str()) else {
            return Err("a language file name is not Unicode".into());
        };
        write!(list, "({tag:?}, include_str!({path:?})),")?;
    }
    list.push(']');
    fs::write(Path::new(&env::var("OUT_DIR")?).join("languages.rs"), list)?;
    Ok(())
}
