fn main() {
    // Tauri does not look at the icon again by itself: a new one would not get into the exe until something else changed.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build()
}
