# fltk-webview

This provides webview functionality for embedded fltk windows.

## Usage
Add fltk-webview to your fltk application's Cargo.toml file:
```toml
[dependencies]
fltk = "1"
fltk-webview = "0.5"
```

Then you can embed a webview using fltk_webview::Webview::create:
```rust
use fltk::{app, prelude::*, window};
use fltk_webview::*;

fn main() {
    let app = app::App::default();
    let mut win = window::Window::default()
        .with_size(800, 600)
        .with_label("Webview");
    let mut wv_win = window::Window::default()
        .with_size(790, 590)
        .center_of_parent();
    win.end();
    win.make_resizable(true);
    win.show();

    let wv = Webview::create(false, &mut wv_win);
    wv.navigate("https://google.com").unwrap();

    app.run().unwrap();
}
```

The window passed to `Webview::create` must already be shown, and should be an empty
subwindow reserved for the webview. Its own callbacks are left alone, but on Windows and
macOS `create` takes over callbacks of the top level window (see the docs of `create`).

The webview is destroyed when the `Webview` handle and all of its clones are dropped, so
keep the handle around for as long as the webview is needed.

## Dependencies
- fltk-rs's dependencies, which can be found [here](https://github.com/fltk-rs/fltk-rs#dependencies).
- On Windows: No other dependencies.
- On macOS: No other dependencies.
- On Linux (X11 only): WebKitGTK (the GTK 3 build) and X11 dev packages.
    - Debian-based distros: `sudo apt-get install libwebkit2gtk-4.1-dev libx11-dev`.
    - RHEL-based distros: `sudo dnf install webkit2gtk4.1-devel libX11-devel`.

## Linux Notes
- This crate supports X11 only on Linux, where the webview is embedded using XEmbed
  (`GtkPlug`). Wayland sessions work through XWayland.
- GTK is restricted to its X11 backend automatically. If fltk is built with its
  `use-wayland` feature, force its X11 backend as well: `FLTK_BACKEND=x11`.
- If you see blanking, try: `WEBKIT_DISABLE_COMPOSITING_MODE=1`.

![alt_test](screenshots/ex.jpg)

![alt_test](screenshots/markup.jpg)
