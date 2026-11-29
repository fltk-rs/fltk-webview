#![allow(clippy::needless_doctest_main)]
#![doc = include_str!("../README.md")]

use fltk::{
    app, enums,
    prelude::{GroupExt, WidgetBase, WidgetExt, WindowExt},
    window,
};
use fltk_webview_sys as wv;
use std::cell::Cell;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use std::os::raw;
use std::rc::Rc;
pub use wv::SizeHint;
pub use wv::Webview;

const CREATE_FAILED: &str = "Failed to create the webview";

/// Make the host window cover its parent. Returns false if it had to be resized for that,
/// in which case the resize callback runs again with the final size.
fn fills_parent(host: &mut window::Window) -> bool {
    if let Some(parent) = host.parent() {
        let (w, h) = (parent.w(), parent.h());
        if (host.x(), host.y(), host.w(), host.h()) != (0, 0, w, h) {
            host.resize(0, 0, w, h);
            return false;
        }
    }
    true
}

/// Create a [`Webview`] embedded in an fltk window.
pub trait FromFltkWindow {
    /// Create a Webview inside an fltk window, which the webview fills and follows in size.
    ///
    /// The window should be an empty subwindow reserved for the webview. The webview is
    /// hosted in a child window which `create` adds to it, so the callbacks of `win`
    /// itself are left alone. The callbacks of the top level window containing `win` are
    /// taken over on some platforms, and any you set yourself conflict with the webview:
    /// - On Windows: its `handle` and its window callback (`set_callback`).
    /// - On macOS: its window callback (`set_callback`).
    ///
    /// The webview is destroyed, and removed from `win`, when the returned handle and all
    /// of its clones are dropped: keep the handle around for as long as the webview is
    /// needed. A clone captured by a closure passed to `bind` keeps the webview alive, use
    /// the webview which the closure receives instead.
    ///
    /// On Linux only X11 is supported.
    ///
    /// # Panics
    /// Panics if the window isn't shown yet, or if the webview can't be created (for
    /// example when the WebView2 runtime is missing on Windows, or when fltk or GTK
    /// aren't running on X11 on Linux).
    fn create(debug: bool, win: &mut window::Window) -> Webview;
}

impl FromFltkWindow for Webview {
    fn create(debug: bool, win: &mut window::Window) -> Webview {
        assert!(
            win.shown(),
            "The window must be shown before creating the webview"
        );
        // The webview and the callbacks it needs live in a window of our own, so that the
        // caller's window keeps its callbacks.
        win.begin();
        let mut host = window::Window::new(0, 0, win.w(), win.h(), None);
        host.end();
        win.end();
        host.set_color(enums::Color::White);
        // Makes fltk resize the host along with `win`. The geometry it picks is corrected
        // by fills_parent, since it's wrong when `win` starts out empty (0 sized).
        win.resizable(&host);
        host.show();

        // Cleared once the webview is destroyed, after which the callbacks do nothing.
        let alive = Rc::new(Cell::new(true));
        let inner;
        unsafe {
            #[cfg(target_os = "windows")]
            {
                extern "C" {
                    pub fn move_focus(wv: *mut wv::webview_t);
                }
                extern "system" {
                    pub fn SetFocus(child: *mut ()) -> *mut ();
                    pub fn CoInitializeEx(pvReserved: *mut (), dwCoInit: u32) -> i32;
                    pub fn SetParent(child: *mut (), parent: *mut ()) -> *mut ();
                    pub fn SetWindowPos(
                        hwnd: *mut (),
                        hwnd_insert_after: *mut (),
                        x: i32,
                        y: i32,
                        cx: i32,
                        cy: i32,
                        flags: u32,
                    ) -> i32;
                    pub fn SetWindowLongW(hwnd: *mut (), index: i32, new_long: i32) -> i32;
                }
                const COINIT_APARTMENTTHREADED: u32 = 0x2;
                CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
                inner = wv::webview_create(debug as i32, std::ptr::null_mut());
                assert!(
                    !inner.is_null(),
                    "{}, is the WebView2 runtime installed?",
                    CREATE_FAILED
                );
                wv::webview_set_size(inner, host.w(), host.h(), 3);
                let wv_hwnd = wv::webview_get_window(inner);
                // Manually set the webview window as a child and position it
                const GWL_STYLE: i32 = -16;
                const WS_CHILD: i32 = 0x40000000;
                const WS_VISIBLE: i32 = 0x10000000;
                const SWP_NOZORDER: u32 = 0x0004;
                const SWP_NOACTIVATE: u32 = 0x0010;
                const SWP_FRAMECHANGED: u32 = 0x0020;
                // Change window style to WS_CHILD to remove decorations
                SetWindowLongW(wv_hwnd as _, GWL_STYLE, WS_CHILD | WS_VISIBLE);
                SetParent(wv_hwnd as _, host.raw_handle() as _);
                SetWindowPos(
                    wv_hwnd as _,
                    std::ptr::null_mut(),
                    0,
                    0,
                    host.w(),
                    host.h(),
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
                move_focus(inner as *mut _);
                host.resize_callback({
                    let alive = alive.clone();
                    move |w, _, _, _, _| {
                        if alive.get() && fills_parent(w) {
                            wv::webview_set_size(inner, w.w(), w.h(), 3);
                        }
                    }
                });
                host.resize(host.x(), host.y(), host.w(), host.h());
                host.handle({
                    let alive = alive.clone();
                    move |_w, ev| {
                        if ev == enums::Event::Focus && alive.get() {
                            move_focus(inner as *mut _);
                            true
                        } else {
                            false
                        }
                    }
                });
                let mut topwin =
                    window::Window::from_widget_ptr(win.top_window().unwrap().as_widget_ptr());
                topwin.set_callback(|t| {
                    if app::event() == enums::Event::Close {
                        t.hide();
                    }
                });
                topwin.assume_derived();
                topwin.handle(move |w, ev| match ev {
                    fltk::enums::Event::Push => {
                        SetFocus(w.raw_handle() as _);
                        true
                    }
                    _ => false,
                });
            }
            #[cfg(target_os = "macos")]
            {
                pub enum NSWindow {}
                extern "C" {
                    pub fn make_delegate(
                        child: *mut NSWindow,
                        parent: *mut NSWindow,
                        add_menu: i32,
                    );
                    pub fn my_close_win(win: *mut NSWindow);
                }
                let handle = host.raw_handle();
                inner = wv::webview_create(debug as i32, handle as _);
                assert!(!inner.is_null(), "{}", CREATE_FAILED);
                make_delegate(wv::webview_get_window(inner) as _, handle as _, 1);
                host.resize_callback({
                    let alive = alive.clone();
                    move |w, _, _, _, _| {
                        if alive.get() && fills_parent(w) {
                            wv::webview_set_size(inner, w.w(), w.h(), 0);
                        }
                    }
                });
                host.resize(host.x(), host.y(), host.w(), host.h());
                let mut topwin =
                    window::Window::from_widget_ptr(win.top_window().unwrap().as_widget_ptr());
                topwin.set_callback({
                    let alive = alive.clone();
                    move |t| {
                        if app::event() == enums::Event::Close {
                            // The window goes away with the webview still in it, which
                            // from then on must not be touched, not even to destroy it.
                            if alive.replace(false) {
                                my_close_win(wv::webview_get_window(inner) as _);
                            }
                            t.hide();
                        }
                    }
                });
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            let plug;
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            {
                // The webview lives in a GtkPlug created inside the fltk window (XEmbed),
                // see gtk_helper.c.
                extern "C" {
                    fn fl_wv_gtk_init() -> raw::c_int;
                    fn fl_wv_x_sync(fl_display: *mut raw::c_void);
                    fn fl_wv_plug_new(parent: raw::c_ulong) -> *mut raw::c_void;
                    fn fl_wv_plug_show(
                        plug: *mut raw::c_void,
                        w: raw::c_int,
                        h: raw::c_int,
                    ) -> raw::c_int;
                    fn fl_wv_plug_resize(plug: *mut raw::c_void, w: raw::c_int, h: raw::c_int);
                    fn fl_wv_plug_focus(plug: *mut raw::c_void);
                    fn fl_wv_process_events(max: raw::c_int);
                }
                assert!(
                    fltk_sys::fl::Fl_using_wayland() == 0,
                    "{}: fltk is running on Wayland, set FLTK_BACKEND=x11",
                    CREATE_FAILED
                );
                assert!(
                    fl_wv_gtk_init() != 0,
                    "{}: GTK couldn't be initialized on X11",
                    CREATE_FAILED
                );
                fl_wv_x_sync(app::display() as _);
                plug = fl_wv_plug_new(host.raw_handle() as _);
                assert!(!plug.is_null(), "{}", CREATE_FAILED);
                inner = wv::webview_create(debug as i32, plug);
                assert!(!inner.is_null(), "{}", CREATE_FAILED);
                // The first call to set_size adds the webview to the plug.
                wv::webview_set_size(inner, host.w().max(1), host.h().max(1), 0);
                assert!(
                    fl_wv_plug_show(plug, host.w(), host.h()) != 0,
                    "{}",
                    CREATE_FAILED
                );
                fl_wv_plug_focus(plug);

                host.resize_callback({
                    let alive = alive.clone();
                    move |w, _, _, _, _| {
                        if alive.get() && fills_parent(w) {
                            fl_wv_plug_resize(plug, w.w(), w.h());
                        }
                    }
                });
                // Clicks in the webview are handled on the GTK side. This passes on the
                // focus when fltk gives it to the window, for example on keyboard navigation.
                host.handle({
                    let alive = alive.clone();
                    move |_, ev| {
                        if ev == enums::Event::Focus && alive.get() {
                            fl_wv_plug_focus(plug);
                            true
                        } else {
                            false
                        }
                    }
                });

                // Drive the GTK main loop from fltk's. One timer serves all webviews.
                static PUMP: std::sync::Once = std::sync::Once::new();
                PUMP.call_once(|| {
                    app::add_timeout3(0.016, |handle| {
                        fl_wv_process_events(100);
                        app::repeat_timeout3(0.016, handle);
                    });
                });
            }

            // Runs when the last handle to the webview is dropped.
            Webview::from_raw_with_destructor(inner, move |inner| {
                if alive.replace(false) {
                    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
                    {
                        extern "C" {
                            fn fl_wv_plug_destroy(
                                plug: *mut raw::c_void,
                                webview: *mut raw::c_void,
                            );
                        }
                        fl_wv_plug_destroy(plug, inner);
                    }
                    // The webview refers to the native window of `host`, which is gone if
                    // fltk hid or deleted it. In that case there's nothing left to free
                    // safely, and the webview's memory is leaked.
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    if !host.was_deleted() && host.shown() {
                        wv::webview_destroy(inner);
                    }
                }
                if !host.was_deleted() {
                    app::delete_widget(host);
                }
            })
        }
    }
}
