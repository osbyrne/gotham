#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ServiceManagement/ServiceManagement.h>
#include <pthread.h>
#include <stdint.h>
#include <string.h>

enum {
    GOTHAM_TRAY_NONE = 0,
    GOTHAM_TRAY_OPEN = 1,
    GOTHAM_TRAY_SYNC = 2,
    GOTHAM_TRAY_TOGGLE_CAPTURE = 3,
    GOTHAM_TRAY_QUIT = 4,
};

#define GOTHAM_QUEUE_CAP 64

typedef struct {
    int64_t items[GOTHAM_QUEUE_CAP];
    uint32_t head;
    uint32_t tail;
    uint32_t count;
    pthread_mutex_t mu;
} IntQueue;

static IntQueue g_tray_queue = { .mu = PTHREAD_MUTEX_INITIALIZER };
static IntQueue g_activity_queue = { .mu = PTHREAD_MUTEX_INITIALIZER };

static void queue_push(IntQueue *q, int64_t value) {
    pthread_mutex_lock(&q->mu);
    if (q->count < GOTHAM_QUEUE_CAP) {
        q->items[q->tail] = value;
        q->tail = (q->tail + 1u) % GOTHAM_QUEUE_CAP;
        q->count++;
    }
    pthread_mutex_unlock(&q->mu);
}

static int64_t queue_pop(IntQueue *q, int64_t empty_val) {
    int64_t out = empty_val;
    pthread_mutex_lock(&q->mu);
    if (q->count > 0) {
        out = q->items[q->head];
        q->head = (q->head + 1u) % GOTHAM_QUEUE_CAP;
        q->count--;
    }
    pthread_mutex_unlock(&q->mu);
    return out;
}

static void wake_appkit(void) {
    if (!NSApp) return;
    NSEvent *wake = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                       location:NSZeroPoint
                                  modifierFlags:0
                                      timestamp:0
                                   windowNumber:0
                                        context:nil
                                        subtype:0
                                          data1:0
                                          data2:0];
    if (wake) {
        [NSApp postEvent:wake atStart:YES];
    }
}

@interface GothamTrayTarget : NSObject
@end

@implementation GothamTrayTarget
- (void)onOpen:(id)sender {
    (void)sender;
    queue_push(&g_tray_queue, GOTHAM_TRAY_OPEN);
    wake_appkit();
}
- (void)onSync:(id)sender {
    (void)sender;
    queue_push(&g_tray_queue, GOTHAM_TRAY_SYNC);
    wake_appkit();
}
- (void)onToggleCapture:(id)sender {
    (void)sender;
    queue_push(&g_tray_queue, GOTHAM_TRAY_TOGGLE_CAPTURE);
    wake_appkit();
}
- (void)onQuit:(id)sender {
    (void)sender;
    queue_push(&g_tray_queue, GOTHAM_TRAY_QUIT);
    wake_appkit();
}
@end

static NSStatusItem *g_status_item = nil;
static GothamTrayTarget *g_tray_target = nil;
static NSMenuItem *g_item_status = nil;
static NSMenuItem *g_item_sync = nil;
static NSMenuItem *g_item_capture = nil;
static BOOL g_activity_observing = NO;

static NSString *nsstring_from_bytes(const uint8_t *ptr, uint64_t len) {
    if (!ptr || len == 0) return @"";
    NSString *s = [[NSString alloc] initWithBytes:ptr length:(NSUInteger)len encoding:NSUTF8StringEncoding];
    return s ? s : @"";
}

uint64_t gotham_mac_tray_init(const uint8_t *icon_path_ptr, uint64_t icon_path_len) {
    @autoreleasepool {
        if (g_status_item) return 1;
        g_tray_target = [[GothamTrayTarget alloc] init];
        g_status_item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSSquareStatusItemLength];
        if (!g_status_item) return 0;

        NSString *iconPath = nsstring_from_bytes(icon_path_ptr, icon_path_len);
        NSImage *img = nil;
        if (iconPath.length > 0) {
            img = [[NSImage alloc] initWithContentsOfFile:iconPath];
        }
        if (!img) {
            NSString *bundleIcon = [[NSBundle mainBundle] pathForResource:@"menu" ofType:@"png"];
            if (bundleIcon) {
                img = [[NSImage alloc] initWithContentsOfFile:bundleIcon];
            }
        }
        if (!img) {
            if (@available(macOS 11.0, *)) {
                img = [NSImage imageWithSystemSymbolName:@"eye" accessibilityDescription:@"Gotham"];
            }
        }
        if (img) {
            img.template = YES;
            img.size = NSMakeSize(18.0, 18.0);
            g_status_item.button.image = img;
            g_status_item.button.imagePosition = NSImageOnly;
        } else {
            g_status_item.button.title = @"G";
        }
        g_status_item.button.toolTip = @"Gotham";

        NSMenu *menu = [[NSMenu alloc] initWithTitle:@"Gotham"];
        menu.autoenablesItems = NO;

        g_item_status = [[NSMenuItem alloc] initWithTitle:@"Checking capture…" action:nil keyEquivalent:@""];
        g_item_status.enabled = NO;
        [menu addItem:g_item_status];

        NSMenuItem *openItem = [[NSMenuItem alloc] initWithTitle:@"Open Gotham" action:@selector(onOpen:) keyEquivalent:@""];
        openItem.target = g_tray_target;
        openItem.enabled = YES;
        [menu addItem:openItem];

        g_item_sync = [[NSMenuItem alloc] initWithTitle:@"Sync local" action:@selector(onSync:) keyEquivalent:@""];
        g_item_sync.target = g_tray_target;
        g_item_sync.enabled = YES;
        [menu addItem:g_item_sync];

        g_item_capture = [[NSMenuItem alloc] initWithTitle:@"Start capture" action:@selector(onToggleCapture:) keyEquivalent:@""];
        g_item_capture.target = g_tray_target;
        g_item_capture.enabled = YES;
        [menu addItem:g_item_capture];

        [menu addItem:[NSMenuItem separatorItem]];

        NSMenuItem *quitItem = [[NSMenuItem alloc] initWithTitle:@"Quit Gotham" action:@selector(onQuit:) keyEquivalent:@""];
        quitItem.target = g_tray_target;
        quitItem.enabled = YES;
        [menu addItem:quitItem];

        g_status_item.menu = menu;
        return 1;
    }
}

uint64_t gotham_mac_tray_update(const uint8_t *status_ptr, uint64_t status_len, uint64_t capture_on, uint64_t syncing) {
    @autoreleasepool {
        if (!g_status_item) return 0;
        NSString *status = nsstring_from_bytes(status_ptr, status_len);
        if (g_item_status && ![g_item_status.title isEqualToString:status]) {
            g_item_status.title = status;
        }
        NSString *capTitle = capture_on ? @"Pause capture" : @"Start capture";
        if (g_item_capture && ![g_item_capture.title isEqualToString:capTitle]) {
            g_item_capture.title = capTitle;
        }
        NSString *syncTitle = syncing ? @"Syncing local…" : @"Sync local";
        if (g_item_sync) {
            if (![g_item_sync.title isEqualToString:syncTitle]) {
                g_item_sync.title = syncTitle;
            }
            g_item_sync.enabled = syncing ? NO : YES;
        }
        return 1;
    }
}

uint64_t gotham_mac_tray_poll(void) {
    return (uint64_t)queue_pop(&g_tray_queue, GOTHAM_TRAY_NONE);
}

void gotham_mac_tray_shutdown(void) {
    @autoreleasepool {
        if (g_status_item) {
            [[NSStatusBar systemStatusBar] removeStatusItem:g_status_item];
            g_status_item = nil;
        }
        g_item_status = nil;
        g_item_sync = nil;
        g_item_capture = nil;
        g_tray_target = nil;
    }
}

int64_t gotham_mac_login_item(int64_t change) {
    @autoreleasepool {
        if (@available(macOS 13.0, *)) {
            SMAppService *service = SMAppService.mainAppService;
            if (change == 1 && ![service registerAndReturnError:NULL]) return -1;
            if (change == 0 && ![service unregisterAndReturnError:NULL]) return -1;
            if (service.status == SMAppServiceStatusRequiresApproval) return -2;
            return service.status == SMAppServiceStatusEnabled ? 1 : 0;
        }
        return -1;
    }
}

static NSString *focused_title(pid_t pid) {
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app) return nil;
    AXUIElementSetMessagingTimeout(app, 0.25);
    CFTypeRef window = NULL, title = NULL;
    if (AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute, &window) == kAXErrorSuccess && window) {
        AXUIElementCopyAttributeValue((AXUIElementRef)window, kAXTitleAttribute, &title);
        CFRelease(window);
    }
    CFRelease(app);
    id value = CFBridgingRelease(title);
    return [value isKindOfClass:NSString.class] ? (NSString *)value : nil;
}

uint64_t gotham_mac_titles_available(void) {
    return AXIsProcessTrusted() ? 1u : 0u;
}

uint64_t gotham_mac_open_accessibility(void) {
    @autoreleasepool {
        NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"];
        return [NSWorkspace.sharedWorkspace openURL:url] ? 1u : 0u;
    }
}

uint64_t gotham_mac_observe_activity(void) {
    @autoreleasepool {
        if (g_activity_observing) return 1;
        g_activity_observing = YES;
        NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
        NSArray<NSNotificationName> *names = @[
            NSWorkspaceDidActivateApplicationNotification,
            NSWorkspaceWillSleepNotification,
            NSWorkspaceDidWakeNotification,
            NSWorkspaceScreensDidSleepNotification,
            NSWorkspaceScreensDidWakeNotification,
            NSWorkspaceSessionDidResignActiveNotification,
            NSWorkspaceSessionDidBecomeActiveNotification,
        ];
        [names enumerateObjectsUsingBlock:^(NSNotificationName name, NSUInteger index, BOOL *stop) {
            (void)stop;
            [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *event) {
                (void)event;
                queue_push(&g_activity_queue, (int64_t)index);
                wake_appkit();
            }];
        }];
        return 1;
    }
}

int64_t gotham_mac_poll_activity_event(void) {
    return queue_pop(&g_activity_queue, -1);
}

uint64_t gotham_mac_sample_activity(uint64_t titles, uint8_t *out_ptr, uint64_t out_len) {
    if (!out_ptr || out_len == 0) return 0;
    @autoreleasepool {
        NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
        NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
        NSString *bundle = app.bundleIdentifier ?: @"";
        NSString *name = app.localizedName ?: @"";
        NSString *kind = @"active";
        NSString *title = @"";
        if (!session || [session[@"CGSSessionScreenIsLocked"] boolValue] ||
            [bundle isEqual:@"com.apple.loginwindow"] || CGDisplayIsAsleep(CGMainDisplayID())) {
            kind = @"locked";
        } else if (CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState,
                                                          kCGAnyInputEventType) >= 120) {
            kind = @"idle";
        } else if (!name.length || [@[
                       @"com.apple.Passwords",
                       @"com.apple.keychainaccess",
                       @"com.1password.1password",
                       @"com.agilebits.onepassword7",
                       @"com.bitwarden.desktop",
                   ] containsObject:bundle] ||
                   [@[
                       @"Passwords",
                       @"1Password",
                       @"Bitwarden",
                       @"Keychain Access",
                   ] containsObject:name]) {
            kind = @"excluded";
        } else if (titles && AXIsProcessTrusted()) {
            title = focused_title(app.processIdentifier) ?: @"";
            if (title.length > 300) {
                title = [title substringToIndex:300];
            }
        }
        BOOL active = [kind isEqual:@"active"];
        NSDictionary *payload = @{
            @"kind": kind,
            @"app": active ? name : @"",
            @"bundle": active ? bundle : @"",
            @"title": title,
        };
        NSData *json = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
        if (!json || json.length == 0 || json.length > out_len) return 0;
        memcpy(out_ptr, json.bytes, json.length);
        return (uint64_t)json.length;
    }
}
