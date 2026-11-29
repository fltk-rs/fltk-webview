use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=src/gtk_helper.c");
    println!("cargo:rerun-if-changed=src/cocoa_helper.m");
    println!("cargo:rerun-if-changed=src/win32_helper.c");

    // cfg!(target_os) in a build script describes the host, so ask cargo for the target.
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    match target_os.as_str() {
        "macos" => compile_cocoa_helper(),
        "windows" => compile_win32_helper(),
        _ => compile_gtk_helper(),
    }
}

fn compile_gtk_helper() {
    let gtk = pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("gtk+-3.0")
        .expect("pkg-config couldn't find gtk+-3.0, install the GTK 3 development package");
    let x11 = pkg_config::Config::new()
        .probe("x11")
        .expect("pkg-config couldn't find x11, install the X11 development package");
    let mut build = cc::Build::new();
    build.file("src/gtk_helper.c");
    build.includes(&gtk.include_paths);
    build.includes(&x11.include_paths);
    for (name, value) in &gtk.defines {
        build.define(name, value.as_deref());
    }
    build.compile("gtkwid");
}

fn compile_cocoa_helper() {
    let mut build = cc::Build::new();
    build.file("src/cocoa_helper.m");
    build.compile("cocoa");
}

fn compile_win32_helper() {
    let mut build = cc::Build::new();
    build.file("src/win32_helper.c");
    build.include(wv_sys_path("DEP_WV_WEBVIEW2_INCLUDE"));
    build.include(wv_sys_path("DEP_WV_INCLUDE"));
    build.compile("windows");
}

/// A header directory exported by the wv-sys build script.
fn wv_sys_path(var: &str) -> PathBuf {
    let path = env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| panic!("{} isn't set, wv-sys 0.3 or later is required", var));
    assert!(
        path.exists(),
        "wv-sys headers not found at {}",
        path.display()
    );
    path
}
