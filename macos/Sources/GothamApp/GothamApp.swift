import AppKit
import SwiftUI

@main
struct GothamApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate

    var body: some Scene {
        Window("Gotham", id: "main") {
            if let store = delegate.store {
                ContentView(store: store)
                    .frame(minWidth: 760, minHeight: 520)
                    .background(WindowAccessor { window in
                        delegate.attachMainWindow(window)
                    })
                    .onAppear {
                        if delegate.startInBackground {
                            delegate.hideMainWindow()
                            delegate.startInBackground = false
                        }
                    }
            } else {
                StartupErrorView(message: delegate.startupError ?? "Could not start the Gotham worker.")
                    .frame(width: 480, height: 220)
            }
        }
        .defaultSize(width: 1120, height: 760)
        .windowToolbarStyle(.unified)
        .commands {
            CommandGroup(replacing: .newItem) {}
            CommandMenu("View") {
                Button("Toggle Sidebar") {
                    delegate.store?.toggleSidebar()
                }
                .keyboardShortcut("b", modifiers: .control)

                Button("Refresh") {
                    if let store = delegate.store {
                        Task { await store.refresh() }
                    }
                }
                .keyboardShortcut("r", modifiers: .command)

                Button("Settings") {
                    delegate.store?.navigate(to: .settings)
                }
                .keyboardShortcut(",", modifiers: .control)

                Divider()

                ForEach(Array(GothamPage.sidebarPages.enumerated()), id: \.offset) { index, page in
                    Button(page.title) {
                        delegate.store?.navigate(to: page)
                    }
                    .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
                }
            }
        }
    }
}

private struct StartupErrorView: View {
    let message: String

    var body: some View {
        VStack(spacing: 14) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.largeTitle)
                .foregroundStyle(.orange)
            Text("Gotham could not start")
                .font(.headline)
            Text(message)
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .textSelection(.enabled)
            Button("Quit") {
                NSApp.terminate(nil)
            }
            .buttonStyle(.glassProminent)
        }
        .padding(28)
    }
}

private struct WindowAccessor: NSViewRepresentable {
    let onAttach: (NSWindow) -> Void

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        DispatchQueue.main.async {
            if let window = view.window {
                onAttach(window)
            }
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var store: AppStore?
    var startupError: String?
    var startInBackground: Bool = false

    private let host = MacHostServices()
    private let worker = StdioWorkerClient()
    private weak var mainWindow: NSWindow?
    private var isQuitting = false
    private var sampleTimer: Timer?

    private var statusItem: NSStatusItem?
    private var statusMenuItem: NSMenuItem?
    private var syncMenuItem: NSMenuItem?
    private var captureMenuItem: NSMenuItem?

    override init() {
        super.init()
        let args = CommandLine.arguments
        startInBackground = args.contains("--background")
        let startCapture = args.contains("--capture")

        do {
            try worker.start(startCapture: startCapture)
            let appStore = AppStore(worker: worker, host: host)
            appStore.onTrayStateChanged = { [weak self] status, captureOn, syncing in
                self?.updateTray(status: status, captureEnabled: captureOn, syncing: syncing)
            }
            appStore.onRequestQuit = { [weak self] in
                self?.quitApp()
            }
            self.store = appStore
        } catch {
            self.startupError = error.localizedDescription
        }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        setupTray()

        guard let store else { return }

        host.observeWorkspaceEvents { [weak store] index in
            store?.handleWorkspaceEvent(index)
        }

        sampleTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak store] _ in
            Task { @MainActor in
                store?.tickTimer()
            }
        }

        Task {
            await store.bootstrap()
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        showMainWindow()
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        sampleTimer?.invalidate()
        sampleTimer = nil
        host.stopObserving()
        if let statusItem {
            NSStatusBar.system.removeStatusItem(statusItem)
            self.statusItem = nil
        }
        worker.terminateSync()
    }

    func attachMainWindow(_ window: NSWindow) {
        guard mainWindow !== window else { return }
        mainWindow = window
        window.delegate = self
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        if isQuitting {
            return true
        }
        sender.orderOut(nil)
        return false
    }

    func showMainWindow() {
        store?.refreshHostPermissions()
        if let window = mainWindow {
            window.makeKeyAndOrderFront(nil)
        } else if let window = NSApp.windows.first(where: { $0.canBecomeMain }) {
            mainWindow = window
            window.delegate = self
            window.makeKeyAndOrderFront(nil)
        }
        NSApp.activate(ignoringOtherApps: true)
    }

    func hideMainWindow() {
        mainWindow?.orderOut(nil)
    }

    private func setupTray() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        let img = loadMenuIcon()
        img?.isTemplate = true
        img?.size = NSSize(width: 18, height: 18)
        item.button?.image = img
        item.button?.imagePosition = .imageOnly
        item.button?.toolTip = "Gotham"

        let menu = NSMenu(title: "Gotham")
        menu.autoenablesItems = false

        let statusLine = NSMenuItem(title: "Checking capture…", action: nil, keyEquivalent: "")
        statusLine.isEnabled = false
        menu.addItem(statusLine)

        let openItem = NSMenuItem(title: "Open Gotham", action: #selector(onTrayOpen), keyEquivalent: "")
        openItem.target = self
        menu.addItem(openItem)

        let syncItem = NSMenuItem(title: "Sync local", action: #selector(onTraySync), keyEquivalent: "")
        syncItem.target = self
        menu.addItem(syncItem)

        let captureItem = NSMenuItem(title: "Start capture", action: #selector(onTrayToggleCapture), keyEquivalent: "")
        captureItem.target = self
        menu.addItem(captureItem)

        menu.addItem(.separator())

        let quitItem = NSMenuItem(title: "Quit Gotham", action: #selector(onTrayQuit), keyEquivalent: "")
        quitItem.target = self
        menu.addItem(quitItem)

        item.menu = menu
        self.statusItem = item
        self.statusMenuItem = statusLine
        self.syncMenuItem = syncItem
        self.captureMenuItem = captureItem
    }

    private func loadMenuIcon() -> NSImage? {
        if let bundlePath = Bundle.main.path(forResource: "menu", ofType: "png"),
           let img = NSImage(contentsOfFile: bundlePath)
        {
            return img
        }
        return NSImage(systemSymbolName: "eye", accessibilityDescription: "Gotham")
    }

    private func updateTray(status: String, captureEnabled: Bool, syncing: Bool) {
        if let statusMenuItem, statusMenuItem.title != status {
            statusMenuItem.title = status
        }
        let captureTitle = captureEnabled ? "Pause capture" : "Start capture"
        if let captureMenuItem, captureMenuItem.title != captureTitle {
            captureMenuItem.title = captureTitle
        }
        let syncTitle = syncing ? "Syncing local…" : "Sync local"
        if let syncMenuItem {
            if syncMenuItem.title != syncTitle {
                syncMenuItem.title = syncTitle
            }
            syncMenuItem.isEnabled = !syncing
        }
    }

    @objc private func onTrayOpen() {
        showMainWindow()
    }

    @objc private func onTraySync() {
        store?.queueTraySync()
    }

    @objc private func onTrayToggleCapture() {
        store?.queueTrayToggleCapture()
    }

    @objc private func onTrayQuit() {
        quitApp()
    }

    private func quitApp() {
        isQuitting = true
        Task {
            await store?.shutdown()
            NSApp.terminate(nil)
        }
    }
}
