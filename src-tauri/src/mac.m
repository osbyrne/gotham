#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ServiceManagement/ServiceManagement.h>

void observe_activity(void (*notify)(int)) {
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    NSArray *names = @[NSWorkspaceDidActivateApplicationNotification,
                       NSWorkspaceWillSleepNotification, NSWorkspaceDidWakeNotification,
                       NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
                       NSWorkspaceSessionDidResignActiveNotification, NSWorkspaceSessionDidBecomeActiveNotification];
    [names enumerateObjectsUsingBlock:^(NSString *name, NSUInteger index, BOOL * __unused stop) {
        [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification * __unused event) {
            notify((int)index);
        }];
    }];
}

static NSString *focusedTitle(pid_t pid) {
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    AXUIElementSetMessagingTimeout(app, 0.25);
    CFTypeRef window = NULL, title = NULL;
    if (AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute, &window) == kAXErrorSuccess) {
        AXUIElementCopyAttributeValue((AXUIElementRef)window, kAXTitleAttribute, &title);
        CFRelease(window);
    }
    CFRelease(app);
    id value = CFBridgingRelease(title);
    return [value isKindOfClass:NSString.class] ? value : nil;
}

bool titles_available(void) { return AXIsProcessTrusted(); }

bool open_accessibility_settings(void) {
    NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"];
    return [NSWorkspace.sharedWorkspace openURL:url];
}

void sample_activity(bool titles, void *out, void (*receive)(void *, const char *, const char *, const char *, const char *)) {
    @autoreleasepool {
        NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
        NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
        NSString *bundle = app.bundleIdentifier ?: @"";
        NSString *name = app.localizedName ?: @"";
        NSString *kind = @"active", *title = @"";
        if (!session || [session[@"CGSSessionScreenIsLocked"] boolValue] ||
            [bundle isEqual:@"com.apple.loginwindow"] || CGDisplayIsAsleep(CGMainDisplayID())) {
            kind = @"locked";
        } else if (CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState,
                                                          kCGAnyInputEventType) >= 120) {
            kind = @"idle";
        } else if (!name.length || [@[@"com.apple.Passwords", @"com.apple.keychainaccess",
                     @"com.1password.1password", @"com.agilebits.onepassword7", @"com.bitwarden.desktop"]
                     containsObject:bundle] || [@[@"Passwords", @"1Password", @"Bitwarden", @"Keychain Access"]
                     containsObject:name]) {
            kind = @"excluded";
        } else if (titles && titles_available()) {
            title = focusedTitle(app.processIdentifier) ?: @"";
        }
        BOOL active = [kind isEqual:@"active"];
        receive(out, kind.UTF8String, active ? name.UTF8String : "", active ? bundle.UTF8String : "", title.UTF8String);
    }
}

int login_item(int change) {
    @autoreleasepool {
        if (@available(macOS 13.0, *)) {
            SMAppService *service = SMAppService.mainAppService;
            if (change == 1 && ![service registerAndReturnError:NULL]) return -1;
            if (change == 0 && ![service unregisterAndReturnError:NULL]) return -1;
            if (service.status == SMAppServiceStatusRequiresApproval) return -2;
            return service.status == SMAppServiceStatusEnabled;
        }
        return -1;
    }
}
