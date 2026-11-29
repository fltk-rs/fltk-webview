#import <Cocoa/Cocoa.h>
#include <assert.h>
#include <objc/runtime.h>

@implementation NSWindow (KeyWindow)

- (BOOL)my_canBecomeKeyWindow {
  return YES;
}

@end

@implementation NSView (FLView)
-(BOOL)reset_aux_bitmap {
  return YES;
}
@end

// Cut/copy/paste shortcuts only work in the webview if the app has an Edit menu. Add one to
// the existing main menu, unless the app already has its own.
static void add_edit_menu(void) {
  NSMenu *menubar = [NSApp mainMenu];
  if (!menubar) {
    menubar = [[[NSMenu alloc] initWithTitle:@""] autorelease];
    // The first item of the main menu is the application menu.
    NSMenuItem *appItem = [[[NSMenuItem alloc] initWithTitle:@""
                                                      action:nil
                                               keyEquivalent:@""] autorelease];
    [appItem setSubmenu:[[[NSMenu alloc] initWithTitle:@""] autorelease]];
    [menubar addItem:appItem];
    [NSApp setMainMenu:menubar];
  }
  if ([menubar itemWithTitle:@"Edit"])
    return;

  NSMenu *editMenu = [[[NSMenu alloc] initWithTitle:@"Edit"] autorelease];
  [editMenu addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
  [editMenu addItemWithTitle:@"Copy"
                      action:@selector(copy:)
               keyEquivalent:@"c"];
  [editMenu addItemWithTitle:@"Paste"
                      action:@selector(paste:)
               keyEquivalent:@"v"];
  [editMenu addItemWithTitle:@"Select All"
                      action:@selector(selectAll:)
               keyEquivalent:@"a"];

  NSMenuItem *editItem = [[[NSMenuItem alloc] initWithTitle:@"Edit"
                                                     action:nil
                                              keyEquivalent:@""] autorelease];
  [editItem setSubmenu:editMenu];
  [menubar addItem:editItem];
}

void make_delegate(NSWindow *child, NSWindow *parent, int add_menu) {
  [parent setDelegate:(id)child];
  [child orderWindow:NSWindowAbove relativeTo:[parent windowNumber]];
  // Swap the implementations only once: doing it again for a second webview would
  // restore the original canBecomeKeyWindow.
  static BOOL swizzled = NO;
  if (!swizzled) {
    Method old_method =
        class_getInstanceMethod([child class], @selector(canBecomeKeyWindow));
    Method new_method = class_getInstanceMethod(
        [child class], @selector(my_canBecomeKeyWindow));
    assert(old_method && new_method);
    method_exchangeImplementations(old_method, new_method);
    swizzled = YES;
  }
  [child setIgnoresMouseEvents:NO];
  [child makeKeyAndOrderFront:nil];
  if (add_menu)
    add_edit_menu();
}

void my_close_win(NSWindow *win) {
  NSView *view = [win contentView];
  [view removeFromSuperview];
  [win close];
}
