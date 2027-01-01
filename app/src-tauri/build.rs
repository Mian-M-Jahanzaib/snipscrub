use std::time::UNIX_EPOCH;

use tauri_build::{AppManifest, Attributes};

fn main() {
    // The pages may call these, and only as the files in `capabilities` allow.
    let commands = AppManifest::new().commands(&[
        "last_picture",
        "copy_example",
        "pixels",
        "copy_picture",
        "save_picture",
        "show_saved",
        "elsewhere",
        "show_original",
        "replace_original",
        "settings",
        "change_settings",
        "autostart",
        "change_autostart",
        "about",
        "open_page",
        "quit",
        "notice",
        "reply",
    ]);
    // So the app can tell how old it is without asking anybody.
    let built = UNIX_EPOCH.elapsed().expect("a clock").as_secs() / (24 * 60 * 60);
    println!("cargo:rustc-env=SNIPSCRUB_BUILT={built}");
    tauri_build::try_build(Attributes::new().app_manifest(commands)).expect("a build script");
}
