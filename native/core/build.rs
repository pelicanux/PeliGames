mod game_overlay;
mod installer_verifier;
mod launch_helper;
fn main() {
    launch_helper::build();
    installer_verifier::embed();
    game_overlay::embed();
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // `webrtc-sys` compiles GLib/GIO desktop-capture helpers on Linux with
        // `cargo_metadata(false)`; link them for non-GTK standalone binaries.
        for lib in ["gio-2.0", "gobject-2.0", "glib-2.0"] {
            println!("cargo:rustc-link-lib=dylib={lib}");
        }
    }
}
