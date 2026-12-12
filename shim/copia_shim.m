#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <Security/Security.h>
#import <ServiceManagement/ServiceManagement.h>

#include "copia_shim.h"

static NSString *const kService = @"app.copia.Copia";
static NSString *const kAccount = @"history-key";
static const int kThumbMax = 360;

static void copy_out(NSData *data, uint8_t **out, int32_t *len) {
    if (!data.length) return;
    uint8_t *buf = malloc(data.length);
    if (!buf) return;
    memcpy(buf, data.bytes, data.length);
    *out = buf;
    *len = (int32_t)data.length;
}

static NSData *thumb_png(CGImageRef image) {
    size_t w = CGImageGetWidth(image), h = CGImageGetHeight(image);
    if (!w || !h) return nil;
    double scale = MIN(1.0, (double)kThumbMax / (double)MAX(w, h));
    size_t tw = MAX((size_t)1, (size_t)(w * scale)), th = MAX((size_t)1, (size_t)(h * scale));
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    CGContextRef ctx = CGBitmapContextCreate(NULL, tw, th, 8, 0, space, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    if (!ctx) return nil;
    CGContextSetInterpolationQuality(ctx, kCGInterpolationHigh);
    CGContextDrawImage(ctx, CGRectMake(0, 0, tw, th), image);
    CGImageRef small = CGBitmapContextCreateImage(ctx);
    CGContextRelease(ctx);
    if (!small) return nil;
    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:small];
    CGImageRelease(small);
    return [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
}

int64_t cp_change_count(void) {
    return (int64_t)NSPasteboard.generalPasteboard.changeCount;
}

void cp_read(cp_clip *out) {
    @autoreleasepool {
        memset(out, 0, sizeof *out);
        NSPasteboard *pb = NSPasteboard.generalPasteboard;
        NSArray<NSPasteboardType> *types = pb.types;
        if (!types.count) return;
        if ([types containsObject:@"org.nspasteboard.ConcealedType"] ||
            [types containsObject:@"org.nspasteboard.TransientType"]) {
            out->kind = CP_CONCEALED;
            return;
        }
        NSString *source = NSWorkspace.sharedWorkspace.frontmostApplication.localizedName;
        if (source) strlcpy(out->source, source.UTF8String, sizeof out->source);

        NSArray<NSURL *> *files = [pb readObjectsForClasses:@[ NSURL.class ]
                                                    options:@{NSPasteboardURLReadingFileURLsOnlyKey : @YES}];
        if (files.count) {
            NSMutableArray<NSString *> *paths = [NSMutableArray array];
            for (NSURL *url in files) [paths addObject:url.path];
            copy_out([[paths componentsJoinedByString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding], &out->text,
                     &out->text_len);
            out->kind = CP_FILES;
            return;
        }

        NSString *string = [pb stringForType:NSPasteboardTypeString];
        if (string.length) {
            copy_out([string dataUsingEncoding:NSUTF8StringEncoding], &out->text, &out->text_len);
            out->kind = CP_TEXT;
            return;
        }

        if ([pb canReadObjectForClasses:@[ NSImage.class ] options:nil]) {
            NSImage *image = [[NSImage alloc] initWithPasteboard:pb];
            CGImageRef cg = [image CGImageForProposedRect:NULL context:nil hints:nil];
            if (!cg) return;
            NSData *png = [pb dataForType:NSPasteboardTypePNG];
            if (!png) png = [[[NSBitmapImageRep alloc] initWithCGImage:cg] representationUsingType:NSBitmapImageFileTypePNG
                                                                                         properties:@{}];
            NSData *thumb = thumb_png(cg);
            if (!png.length || !thumb.length) return;
            copy_out(png, &out->png, &out->png_len);
            copy_out(thumb, &out->thumb, &out->thumb_len);
            out->kind = CP_IMAGE;
            return;
        }

        NSArray<NSURL *> *urls = [pb readObjectsForClasses:@[ NSURL.class ] options:nil];
        if (urls.count) {
            copy_out([urls.firstObject.absoluteString dataUsingEncoding:NSUTF8StringEncoding], &out->text,
                     &out->text_len);
            out->kind = CP_URL;
        }
    }
}

void cp_clip_free(cp_clip *clip) {
    free(clip->text);
    free(clip->png);
    free(clip->thumb);
    clip->text = clip->png = clip->thumb = NULL;
}

int32_t cp_write_text(const uint8_t *text, int32_t len) {
    @autoreleasepool {
        NSString *s = [[NSString alloc] initWithBytes:text length:len encoding:NSUTF8StringEncoding];
        if (!s) return -1;
        NSPasteboard *pb = NSPasteboard.generalPasteboard;
        [pb clearContents];
        return [pb setString:s forType:NSPasteboardTypeString] ? 0 : -1;
    }
}

int32_t cp_write_png(const uint8_t *png, int32_t len) {
    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:png length:len];
        NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithData:data];
        NSData *tiff = rep.TIFFRepresentation;
        if (!tiff) return -1;
        NSPasteboard *pb = NSPasteboard.generalPasteboard;
        [pb clearContents];
        [pb declareTypes:@[ NSPasteboardTypePNG, NSPasteboardTypeTIFF ] owner:nil];
        BOOL ok = [pb setData:data forType:NSPasteboardTypePNG] && [pb setData:tiff forType:NSPasteboardTypeTIFF];
        return ok ? 0 : -1;
    }
}

int32_t cp_write_files(const uint8_t *paths, int32_t len) {
    @autoreleasepool {
        NSString *joined = [[NSString alloc] initWithBytes:paths length:len encoding:NSUTF8StringEncoding];
        if (!joined) return -1;
        NSMutableArray<NSURL *> *urls = [NSMutableArray array];
        for (NSString *path in [joined componentsSeparatedByString:@"\n"]) {
            if (path.length) [urls addObject:[NSURL fileURLWithPath:path]];
        }
        NSPasteboard *pb = NSPasteboard.generalPasteboard;
        [pb clearContents];
        return [pb writeObjects:urls] ? 0 : -1;
    }
}

int32_t cp_frontmost_pid(void) {
    NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
    if (!app || app.processIdentifier == getpid()) return 0;
    return app.processIdentifier;
}

bool cp_accessibility_trusted(bool prompt) {
    NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt : @(prompt)};
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
}

static void post_command_v(void) {
    CGEventSourceRef src = CGEventSourceCreate(kCGEventSourceStateCombinedSessionState);
    CGEventRef down = CGEventCreateKeyboardEvent(src, kVK_ANSI_V, true);
    CGEventRef up = CGEventCreateKeyboardEvent(src, kVK_ANSI_V, false);
    CGEventSetFlags(down, kCGEventFlagMaskCommand);
    CGEventSetFlags(up, kCGEventFlagMaskCommand);
    CGEventPost(kCGAnnotatedSessionEventTap, down);
    CGEventPost(kCGAnnotatedSessionEventTap, up);
    CFRelease(down);
    CFRelease(up);
    if (src) CFRelease(src);
}

void cp_paste_into(int32_t pid) {
    NSRunningApplication *app = pid ? [NSRunningApplication runningApplicationWithProcessIdentifier:pid] : nil;
    [NSApp hide:nil];
    if (app) [app activateWithOptions:0];
    if (!AXIsProcessTrusted()) return;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 150 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
        post_command_v();
    });
}

static LAContext *auth_context;

void cp_authenticate(void (*done)(bool ok)) {
    auth_context = [LAContext new];
    NSError *error = nil;
    if (![auth_context canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:&error]) {
        fprintf(stderr, "authentication unavailable: %s\n", error.localizedDescription.UTF8String ?: "unknown");
        done(false);
        return;
    }
    [auth_context evaluatePolicy:LAPolicyDeviceOwnerAuthentication
                 localizedReason:@"unlock your clipboard history"
                           reply:^(BOOL ok, NSError *err) {
                               if (!ok)
                                   fprintf(stderr, "authentication failed: %s\n",
                                           err.localizedDescription.UTF8String ?: "unknown");
                               done(ok);
                           }];
}

int32_t cp_keychain_key(uint8_t *out, int32_t len) {
    @autoreleasepool {
        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kService,
            (__bridge id)kSecAttrAccount : kAccount,
            (__bridge id)kSecReturnData : @YES,
            (__bridge id)kSecMatchLimit : (__bridge id)kSecMatchLimitOne,
        };
        CFTypeRef result = NULL;
        OSStatus st = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
        if (st == errSecSuccess) {
            NSData *data = CFBridgingRelease(result);
            if ((int32_t)data.length != len) return -1;
            memcpy(out, data.bytes, len);
            return 0;
        }
        if (st != errSecItemNotFound) return st;
        if (SecRandomCopyBytes(kSecRandomDefault, len, out) != errSecSuccess) return -1;
        NSDictionary *item = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kService,
            (__bridge id)kSecAttrAccount : kAccount,
            (__bridge id)kSecAttrLabel : @"Copia history key",
            (__bridge id)kSecValueData : [NSData dataWithBytes:out length:len],
        };
        return SecItemAdd((__bridge CFDictionaryRef)item, NULL);
    }
}

double cp_idle_seconds(void) {
    return CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateHIDSystemState, kCGAnyInputEventType);
}

static void (*lock_cb)(void);

void cp_watch_lock_events(void (*on_lock)(void)) {
    lock_cb = on_lock;
    void (^fire)(NSNotification *) = ^(NSNotification *note) {
        (void)note;
        if (lock_cb) lock_cb();
    };
    NSNotificationCenter *ws = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSString *name in @[
             NSWorkspaceWillSleepNotification, NSWorkspaceScreensDidSleepNotification,
             NSWorkspaceSessionDidResignActiveNotification
         ]) {
        [ws addObserverForName:name object:nil queue:NSOperationQueue.mainQueue usingBlock:fire];
    }
    [NSDistributedNotificationCenter.defaultCenter addObserverForName:@"com.apple.screenIsLocked"
                                                               object:nil
                                                                queue:NSOperationQueue.mainQueue
                                                           usingBlock:fire];
}

static void (*hotkey_cb)(void);

static OSStatus hotkey_handler(EventHandlerCallRef next, EventRef event, void *data) {
    (void)next;
    (void)event;
    (void)data;
    if (hotkey_cb) hotkey_cb();
    return noErr;
}

int32_t cp_register_hotkey(void (*on_press)(void)) {
    hotkey_cb = on_press;
    EventTypeSpec spec = {kEventClassKeyboard, kEventHotKeyPressed};
    OSStatus st = InstallApplicationEventHandler(&hotkey_handler, 1, &spec, NULL, NULL);
    if (st != noErr) return st;
    EventHotKeyID id = {'CPIA', 1};
    EventHotKeyRef ref = NULL;
    return RegisterEventHotKey(kVK_ANSI_V, cmdKey | shiftKey, id, GetApplicationEventTarget(), 0, &ref);
}

static NSStatusItem *status_item;
static void (*status_click)(void);

@interface CPStatusTarget : NSObject
- (void)clicked:(id)sender;
@end

@implementation CPStatusTarget
- (void)clicked:(id)sender {
    if (status_click) status_click();
}
@end

static CPStatusTarget *status_target;

void cp_status_item_install(void (*on_click)(void)) {
    @autoreleasepool {
        status_click = on_click;
        status_target = [CPStatusTarget new];
        status_item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        NSImage *image = [NSImage imageWithSystemSymbolName:@"doc.on.clipboard" accessibilityDescription:@"Copia"];
        image.template = YES;
        status_item.button.image = image;
        status_item.button.toolTip = @"Copia";
        status_item.button.target = status_target;
        status_item.button.action = @selector(clicked:);
    }
}

void cp_present_popup(void *ns_view, bool under_status_item) {
    @autoreleasepool {
        NSWindow *win = [(__bridge NSView *)ns_view window];
        if (!win) return;
        [[win standardWindowButton:NSWindowCloseButton] setHidden:YES];
        [[win standardWindowButton:NSWindowMiniaturizeButton] setHidden:YES];
        [[win standardWindowButton:NSWindowZoomButton] setHidden:YES];
        win.titleVisibility = NSWindowTitleHidden;
        win.titlebarAppearsTransparent = YES;
        win.movable = NO;
        win.opaque = NO;
        win.backgroundColor = [NSColor clearColor];
        win.hasShadow = YES;

        NSSize size = win.frame.size;
        NSWindow *bar = status_item.button.window;
        if (under_status_item && bar) {
            NSRect anchor = bar.frame;
            NSRect visible = (bar.screen ?: [NSScreen mainScreen]).visibleFrame;
            CGFloat x = NSMidX(anchor) - size.width / 2;
            x = MAX(NSMinX(visible), MIN(x, NSMaxX(visible) - size.width));
            [win setFrameTopLeftPoint:NSMakePoint(x, NSMinY(anchor) - 6)];
        } else {
            NSPoint mouse = NSEvent.mouseLocation;
            NSScreen *screen = [NSScreen mainScreen];
            for (NSScreen *s in NSScreen.screens) {
                if (NSMouseInRect(mouse, s.frame, NO)) screen = s;
            }
            NSRect visible = screen.visibleFrame;
            CGFloat x = NSMidX(visible) - size.width / 2;
            CGFloat top = NSMaxY(visible) - MAX(0, (visible.size.height - size.height) / 3);
            [win setFrameTopLeftPoint:NSMakePoint(x, top)];
        }
        [win makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];
    }
}

void cp_hide_app(void) {
    [NSApp hide:nil];
}

int32_t cp_login_item_status(void) {
    return (int32_t)SMAppService.mainAppService.status;
}

int32_t cp_login_item_set(bool enabled) {
    @autoreleasepool {
        NSError *error = nil;
        SMAppService *service = SMAppService.mainAppService;
        BOOL ok = enabled ? [service registerAndReturnError:&error] : [service unregisterAndReturnError:&error];
        if (ok) return 0;
        fprintf(stderr, "login item %s failed: %s\n", enabled ? "register" : "unregister",
                error.localizedDescription.UTF8String ?: "unknown error");
        return error && error.code != 0 ? (int32_t)error.code : -1;
    }
}

void cp_login_item_open_settings(void) {
    [SMAppService openSystemSettingsLoginItems];
}
