import AppKit
import ApplicationServices
import CoreGraphics
import Foundation
import ServiceManagement

public enum LoginItemState: Sendable, Equatable {
    case enabled
    case disabled
    case requiresApproval
    case unavailable

    public var isEnabled: Bool {
        self == .enabled
    }

    public var label: String {
        switch self {
        case .enabled: return "On"
        case .disabled: return "Off"
        case .requiresApproval: return "Needs approval in System Settings"
        case .unavailable: return "Unavailable"
        }
    }
}

public protocol HostServices: Sendable {
    @MainActor func loginItemStatus() -> LoginItemState
    @MainActor func setLoginItem(enabled: Bool) -> Result<LoginItemState, HostError>
    @MainActor func titlesTrusted() -> Bool
    @MainActor func openAccessibilitySettings()
    @MainActor func sampleActivity(includeTitles: Bool) -> [String: String]
}

public struct HostError: LocalizedError, Sendable {
    public let message: String
    public var errorDescription: String? { message }
}

@MainActor
public final class MacHostServices: HostServices {
    private static let excludedBundles: Set<String> = [
        "com.apple.Passwords",
        "com.apple.keychainaccess",
        "com.1password.1password",
        "com.agilebits.onepassword7",
        "com.bitwarden.desktop",
    ]

    private static let excludedNames: Set<String> = [
        "Passwords",
        "1Password",
        "Bitwarden",
        "Keychain Access",
    ]

    private var observers: [NSObjectProtocol] = []

    public init() {}

    public func loginItemStatus() -> LoginItemState {
        let service = SMAppService.mainApp
        switch service.status {
        case .enabled: return .enabled
        case .requiresApproval: return .requiresApproval
        case .notRegistered, .notFound: return .disabled
        @unknown default: return .unavailable
        }
    }

    public func setLoginItem(enabled: Bool) -> Result<LoginItemState, HostError> {
        let service = SMAppService.mainApp
        do {
            if enabled {
                try service.register()
            } else {
                try service.unregister()
            }
            return .success(loginItemStatus())
        } catch {
            return .failure(HostError(
                message: "Check Gotham in System Settings → General → Login Items. Use the packaged Mac app."
            ))
        }
    }

    public func titlesTrusted() -> Bool {
        AXIsProcessTrusted()
    }

    public func openAccessibilitySettings() {
        guard let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") else {
            return
        }
        NSWorkspace.shared.open(url)
    }

    public func observeWorkspaceEvents(handler: @escaping @MainActor @Sendable (Int) -> Void) {
        guard observers.isEmpty else { return }
        let center = NSWorkspace.shared.notificationCenter
        let names: [Notification.Name] = [
            NSWorkspace.didActivateApplicationNotification,
            NSWorkspace.willSleepNotification,
            NSWorkspace.didWakeNotification,
            NSWorkspace.screensDidSleepNotification,
            NSWorkspace.screensDidWakeNotification,
            NSWorkspace.sessionDidResignActiveNotification,
            NSWorkspace.sessionDidBecomeActiveNotification,
        ]
        for (index, name) in names.enumerated() {
            let token = center.addObserver(forName: name, object: nil, queue: .main) { _ in
                Task { @MainActor in
                    handler(index)
                }
            }
            observers.append(token)
        }
    }

    public func stopObserving() {
        let center = NSWorkspace.shared.notificationCenter
        for token in observers {
            center.removeObserver(token)
        }
        observers.removeAll()
    }

    public func sampleActivity(includeTitles: Bool) -> [String: String] {
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        let app = NSWorkspace.shared.frontmostApplication
        let bundle = app?.bundleIdentifier ?? ""
        let name = app?.localizedName ?? ""

        let screenLocked = (session?["CGSSessionScreenIsLocked"] as? Bool) ?? false
        let displayAsleep = CGDisplayIsAsleep(CGMainDisplayID()) != 0
        let idleSeconds = CGEventSource.secondsSinceLastEventType(
            .combinedSessionState,
            eventType: CGEventType(rawValue: ~0)!
        )

        var kind = "active"
        var title = ""

        if session == nil || screenLocked || bundle == "com.apple.loginwindow" || displayAsleep {
            kind = "locked"
        } else if idleSeconds >= 120 {
            kind = "idle"
        } else if name.isEmpty || Self.excludedBundles.contains(bundle) || Self.excludedNames.contains(name) {
            kind = "excluded"
        } else if includeTitles, AXIsProcessTrusted(), let pid = app?.processIdentifier {
            title = Self.focusedWindowTitle(pid: pid) ?? ""
            if title.count > 300 {
                title = String(title.prefix(300))
            }
        }

        let isActive = kind == "active"
        return [
            "kind": kind,
            "app": isActive ? name : "",
            "bundle": isActive ? bundle : "",
            "title": title,
        ]
    }

    private static func focusedWindowTitle(pid: pid_t) -> String? {
        let appElement = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(appElement, 0.25)

        var windowRef: CFTypeRef?
        guard AXUIElementCopyAttributeValue(
            appElement,
            kAXFocusedWindowAttribute as CFString,
            &windowRef
        ) == .success, let windowRef else {
            return nil
        }

        var titleRef: CFTypeRef?
        // AXUIElement is a CFTypeRef; safe conditional cast via CFGetTypeID.
        guard CFGetTypeID(windowRef) == AXUIElementGetTypeID() else {
            return nil
        }
        let windowElement = unsafeDowncast(windowRef, to: AXUIElement.self)
        guard AXUIElementCopyAttributeValue(
            windowElement,
            kAXTitleAttribute as CFString,
            &titleRef
        ) == .success else {
            return nil
        }
        return titleRef as? String
    }
}
