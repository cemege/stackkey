//! Generates the Tauri context and the permission list for our own commands.

fn main() {
    // Naming the commands here means the window can call only the ones that a
    // capability file grants, instead of everything that is registered.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_state",
        "save_task",
        "run_key",
        "pick_path",
        "set_autostart",
        "open_firmware_folder",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
    {
        println!("cargo::error={error:#}");
    }
}
