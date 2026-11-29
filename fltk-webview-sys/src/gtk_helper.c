// Embeds the webview into an FLTK window using XEmbed: the webview lives in a GtkPlug
// created directly inside the FLTK window, so the window manager never sees it as a
// toplevel. The FLTK side doesn't implement the XEmbed protocol, so the parts of it that
// GtkPlug relies on (mapping and focus/activation messages) are done here.

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <gtk/gtkx.h>
#include <string.h>

#define XEMBED_EMBEDDED_NOTIFY 0
#define XEMBED_WINDOW_ACTIVATE 1
#define XEMBED_WINDOW_DEACTIVATE 2
#define XEMBED_FOCUS_IN 4
#define XEMBED_FOCUS_OUT 5
#define XEMBED_FOCUS_CURRENT 0

static void xembed_send(GtkWidget *plug, long message, long detail,
                        long data1) {
  GdkWindow *win = gtk_widget_get_window(plug);
  if (!win)
    return;
  GdkDisplay *gdisp = gdk_window_get_display(win);
  Display *disp = GDK_DISPLAY_XDISPLAY(gdisp);
  XEvent ev;
  memset(&ev, 0, sizeof(ev));
  ev.xclient.type = ClientMessage;
  ev.xclient.window = GDK_WINDOW_XID(win);
  ev.xclient.message_type =
      gdk_x11_get_xatom_by_name_for_display(gdisp, "_XEMBED");
  ev.xclient.format = 32;
  ev.xclient.data.l[0] = CurrentTime;
  ev.xclient.data.l[1] = message;
  ev.xclient.data.l[2] = detail;
  ev.xclient.data.l[3] = data1;
  gdk_x11_display_error_trap_push(gdisp);
  XSendEvent(disp, GDK_WINDOW_XID(win), False, NoEventMask, &ev);
  gdk_x11_display_error_trap_pop_ignored(gdisp);
}

// Give the X input focus to the plug, GTK is told about it by on_focus_in.
void fl_wv_plug_focus(GtkWidget *plug) {
  GdkWindow *win = gtk_widget_get_window(plug);
  if (!win)
    return;
  GdkDisplay *gdisp = gdk_window_get_display(win);
  // Fails with BadMatch if the window isn't viewable yet, which is fine.
  gdk_x11_display_error_trap_push(gdisp);
  XSetInputFocus(GDK_DISPLAY_XDISPLAY(gdisp), GDK_WINDOW_XID(win),
                 RevertToParent, CurrentTime);
  gdk_x11_display_error_trap_pop_ignored(gdisp);
  gdk_display_flush(gdisp);
}

// GtkPlug ignores real focus events and expects the embedder to send XEmbed messages
// instead, so translate one into the other.
static gboolean on_focus_in(GtkWidget *plug, GdkEvent *event, gpointer data) {
  (void)event;
  (void)data;
  xembed_send(plug, XEMBED_WINDOW_ACTIVATE, 0, 0);
  xembed_send(plug, XEMBED_FOCUS_IN, XEMBED_FOCUS_CURRENT, 0);
  return FALSE;
}

static gboolean on_focus_out(GtkWidget *plug, GdkEvent *event, gpointer data) {
  (void)event;
  (void)data;
  xembed_send(plug, XEMBED_FOCUS_OUT, 0, 0);
  xembed_send(plug, XEMBED_WINDOW_DEACTIVATE, 0, 0);
  return FALSE;
}

// Clicks inside the webview never reach FLTK, so take the keyboard focus here.
static gboolean on_button_press(GtkWidget *child, GdkEvent *event,
                                gpointer plug) {
  (void)child;
  (void)event;
  fl_wv_plug_focus(GTK_WIDGET(plug));
  return FALSE;
}

// The plug's X window is destroyed along with the FLTK window containing it. GTK would
// react by destroying the plug behind the webview's back, leave that to
// fl_wv_plug_destroy.
static gboolean on_destroy_event(GtkWidget *plug, GdkEvent *event,
                                 gpointer data) {
  (void)plug;
  (void)event;
  (void)data;
  return TRUE;
}

// Initialize GTK on X11. Returns 0 on failure, for example when GTK was already
// initialized by the application with another backend.
int fl_wv_gtk_init(void) {
  if (!gdk_display_get_default()) {
    gdk_set_allowed_backends("x11");
    if (!gtk_init_check(NULL, NULL))
      return 0;
  }
  return GDK_IS_X11_DISPLAY(gdk_display_get_default()) ? 1 : 0;
}

// FLTK and GTK use separate X connections. Make sure the X server has processed
// everything FLTK sent (such as the creation of the parent window) before GTK refers to it.
void fl_wv_x_sync(Display *fl_disp) { XSync(fl_disp, False); }

// Create a plug inside the X window `parent`. The returned widget is a GtkWindow.
GtkWidget *fl_wv_plug_new(unsigned long parent) {
  GtkWidget *plug = gtk_plug_new((Window)parent);
  if (!plug)
    return NULL;
  // Keep the pointer valid until fl_wv_plug_destroy, whatever happens to the widget.
  g_object_ref(plug);
  g_signal_connect(plug, "destroy-event", G_CALLBACK(on_destroy_event), NULL);
  g_signal_connect(plug, "focus-in-event", G_CALLBACK(on_focus_in), NULL);
  g_signal_connect(plug, "focus-out-event", G_CALLBACK(on_focus_out), NULL);
  return plug;
}

// Realize and map the plug, once the webview widget has been added to it.
// Returns 0 on failure.
int fl_wv_plug_show(GtkWidget *plug, int w, int h) {
  if (w < 1)
    w = 1;
  if (h < 1)
    h = 1;
  GtkWidget *child = gtk_bin_get_child(GTK_BIN(plug));
  if (child)
    g_signal_connect(child, "button-press-event", G_CALLBACK(on_button_press),
                     plug);
  gtk_window_resize(GTK_WINDOW(plug), w, h);
  gtk_widget_show_all(plug);
  GdkWindow *win = gtk_widget_get_window(plug);
  if (!win)
    return 0;
  GdkDisplay *gdisp = gdk_window_get_display(win);
  Display *disp = GDK_DISPLAY_XDISPLAY(gdisp);
  Window xid = GDK_WINDOW_XID(win);
  // A plug doesn't map itself, that's up to the embedder.
  gdk_x11_display_error_trap_push(gdisp);
  XMoveResizeWindow(disp, xid, 0, 0, (unsigned)w, (unsigned)h);
  XMapWindow(disp, xid);
  gdk_x11_display_error_trap_pop_ignored(gdisp);
  GdkWindow *socket = gtk_plug_get_socket_window(GTK_PLUG(plug));
  xembed_send(plug, XEMBED_EMBEDDED_NOTIFY, 0,
              socket ? (long)GDK_WINDOW_XID(socket) : 0);
  if (child)
    gtk_widget_grab_focus(child);
  gdk_display_sync(gdisp);
  return 1;
}

void fl_wv_plug_resize(GtkWidget *plug, int w, int h) {
  if (w < 1)
    w = 1;
  if (h < 1)
    h = 1;
  gtk_window_resize(GTK_WINDOW(plug), w, h);
  GdkWindow *win = gtk_widget_get_window(plug);
  if (!win)
    return;
  GdkDisplay *gdisp = gdk_window_get_display(win);
  gdk_x11_display_error_trap_push(gdisp);
  XMoveResizeWindow(GDK_DISPLAY_XDISPLAY(gdisp), GDK_WINDOW_XID(win), 0, 0,
                    (unsigned)w, (unsigned)h);
  gdk_x11_display_error_trap_pop_ignored(gdisp);
  gdk_display_flush(gdisp);
}

int webview_destroy(void *webview);

// Destroy the webview and the plug it lives in.
void fl_wv_plug_destroy(GtkWidget *plug, void *webview) {
  GdkDisplay *gdisp = gtk_widget_get_display(plug);
  // The X windows may already be gone, if the FLTK window was hidden or deleted first.
  gdk_x11_display_error_trap_push(gdisp);
  webview_destroy(webview);
  gtk_widget_destroy(plug);
  gdk_display_flush(gdisp);
  gdk_x11_display_error_trap_pop_ignored(gdisp);
  g_object_unref(plug);
}

// Run up to `max` pending iterations of the GTK main loop without blocking.
void fl_wv_process_events(int max) {
  while (max-- > 0 && gtk_events_pending())
    gtk_main_iteration_do(FALSE);
}
