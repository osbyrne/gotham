import Foundation
import SwiftUI

public enum GothamPage: String, CaseIterable, Identifiable, Sendable {
    case inbox
    case plan
    case events
    case sql
    case ontology
    case dossier
    case calendar
    case sleep
    case meals
    case connectors
    case settings

    public var id: String { rawValue }

    public static let sidebarPages: [GothamPage] = [
        .inbox, .plan, .events, .ontology, .calendar, .sleep, .meals,
    ]

    public static let workspacePages: [GothamPage] = [.inbox, .plan, .events, .ontology]
    public static let schedulePages: [GothamPage] = [.calendar, .sleep, .meals]

    public var title: String {
        switch self {
        case .inbox: return "Inbox"
        case .plan: return "Plan"
        case .events: return "Events"
        case .sql: return "Read-only SQL"
        case .ontology: return "Ontology"
        case .dossier: return "Dossier"
        case .calendar: return "Calendar"
        case .sleep: return "Sleep"
        case .meals: return "Meals"
        case .connectors: return "Connectors"
        case .settings: return "Settings"
        }
    }

    public var symbol: String {
        switch self {
        case .inbox: return "tray.full"
        case .plan: return "checklist"
        case .events: return "list.bullet.rectangle"
        case .sql: return "terminal"
        case .ontology: return "point.3.connected.trianglepath.dotted"
        case .dossier: return "person.text.rectangle"
        case .calendar: return "calendar"
        case .sleep: return "bed.double"
        case .meals: return "fork.knife"
        case .connectors: return "link.circle"
        case .settings: return "gearshape"
        }
    }

    public var sidebarSelection: GothamPage {
        switch self {
        case .sql: return .events
        case .dossier: return .ontology
        case .connectors: return .settings
        default: return self
        }
    }

    public var subtitle: String {
        switch self {
        case .inbox: return "Overview, decisions, commitments, and briefs"
        case .plan: return "Focus tasks and project pacing"
        case .events: return "Search captured activity and synced events"
        case .sql: return "Query your local Gotham database safely"
        case .ontology: return "People, projects, organizations, and topics"
        case .dossier: return "Connected edges, commitments, and recent activity"
        case .calendar: return "Weekly schedule, active focus, and browser minutes"
        case .sleep: return "Typical sleep rhythm and recorded sessions"
        case .meals: return "Daily nutrition summary and recent meals"
        case .connectors: return "OAuth accounts and local sync sources"
        case .settings: return "Appearance, connectors, activity capture, and updates"
        }
    }
}

public enum AppearanceMode: String, CaseIterable, Identifiable, Sendable {
    case system
    case dark
    case light

    public var id: String { rawValue }

    public var label: String {
        switch self {
        case .system: return "System"
        case .dark: return "Dark"
        case .light: return "Light"
        }
    }

    public var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .dark: return .dark
        case .light: return .light
        }
    }
}

public enum ReplyKind: Sendable, Equatable {
    case replace
    case reload
    case saved
    case evidence
    case sync
    case updates
    case install
    case store
    case activity
    case traySync
}

public enum GothamConstants {
    public static let directions = ["outbound", "inbound", "mutual"]
    public static let periods = [1, 7, 30]
    public static let entityKinds = [
        "person", "project", "organization", "topic", "place", "account", "tool", "other",
    ]
    public static let sqlPresets: [(label: String, sql: String)] = [
        (
            "Events by source",
            "SELECT source, count(*) AS events FROM event GROUP BY source ORDER BY events DESC"
        ),
        (
            "Top entities",
            "SELECT e.kind, e.name, count(DISTINCT l.event_id) AS events FROM entity e LEFT JOIN event_entity l ON l.entity_id=e.id GROUP BY e.id ORDER BY events DESC, e.name LIMIT 50"
        ),
        (
            "Open commitments",
            "SELECT direction, statement, datetime(due_at,'unixepoch','localtime') AS due FROM commitment WHERE status='open' ORDER BY due_at NULLS LAST"
        ),
        (
            "Decision audit",
            "SELECT id, action_type, autonomy_tier, status, actor, policy_version, rationale FROM decision_action ORDER BY created_at DESC LIMIT 40"
        ),
    ]
}

@MainActor
@Observable
public final class AppStore {
    public var page: GothamPage = .inbox
    public var appearance: AppearanceMode = .system
    public var compactDensity: Bool = false
    public var columnVisibility: NavigationSplitViewVisibility = .all

    public var data: JSONValue = .null
    public var updatesData: JSONValue = .null
    public var evidence: JSONValue = .null
    public var error: String = ""
    public var notice: String = ""
    public var busy: Bool = false
    public var activeReply: ReplyKind = .replace
    public var shouldRestart: Bool = false

    // View-scoped interactive state
    public var directionIndex: Int = 0
    public var periodDays: Int = 7
    public var expandedKey: String = ""
    public var selectedEntityID: UInt64 = 0
    public var entityKindIndex: Int = 0
    public var calendarDayOffset: Int64 = 0
    public var calendarStart: Int64 = 0
    public var nowProvider: () -> Int64 = { Int64(Date().timeIntervalSince1970) }

    // Draft fields matching Blood's 5-slot model, exposed semantically
    public var field0: String = ""
    public var field1: String = ""
    public var field2: String = ""
    public var field3: String = ""
    public var field4: String = ""

    // Native macOS host state
    public var loginState: LoginItemState = .disabled
    public var captureEnabled: Bool = false
    public var captureTitles: Bool = false
    public var captureFailed: Bool = false
    public var titlesTrusted: Bool = false
    public var traySyncing: Bool = false

    // Queued background operations
    private var pendingActivityStatus: Bool = false
    private var pendingTraySync: Bool = false
    private var pendingTrayToggle: Bool = false
    private var pendingSampleEvent: Int?
    private var lastSampleAt: Int64 = 0

    // Callbacks wired by the app shell
    public var onTrayStateChanged: ((_ status: String, _ captureEnabled: Bool, _ syncing: Bool) -> Void)?
    public var onRequestQuit: (() -> Void)?

    private let worker: any WorkerTransport
    private let host: any HostServices
    private var isShutDown = false

    public init(worker: any WorkerTransport, host: any HostServices) {
        self.worker = worker
        self.host = host
        self.lastSampleAt = nowProvider()
        self.loginState = host.loginItemStatus()
        self.titlesTrusted = host.titlesTrusted()
    }

    public var trayStatusText: String {
        if captureFailed { return "Capture error" }
        if captureEnabled { return "Recording activity" }
        return "Capture paused"
    }

    public var captureStatusText: String {
        if captureFailed { return "Capture error" }
        if captureEnabled { return "Recording foreground app activity" }
        return "Activity capture paused"
    }

    public func syncTray() {
        onTrayStateChanged?(trayStatusText, captureEnabled, traySyncing)
    }

    public func refreshHostPermissions() {
        loginState = host.loginItemStatus()
        titlesTrusted = host.titlesTrusted()
    }

    public func bootstrap() async {
        pendingActivityStatus = true
        syncTray()
        await refresh()
        await drainBackgroundQueue()
    }

    public func handleWorkspaceEvent(_ index: Int) {
        if index > 0 || pendingSampleEvent == nil {
            pendingSampleEvent = index
        }
        Task { await drainBackgroundQueue() }
    }

    public func tickTimer() {
        let now = nowProvider()
        if captureEnabled && pendingSampleEvent == nil && now - lastSampleAt >= 5 {
            pendingSampleEvent = 0
        }
        if !busy {
            Task { await drainBackgroundQueue() }
        }
    }

    public func queueTraySync() {
        guard !traySyncing else { return }
        pendingTraySync = true
        Task { await drainBackgroundQueue() }
    }

    public func queueTrayToggleCapture() {
        pendingTrayToggle = true
        Task { await drainBackgroundQueue() }
    }

    public func toggleSidebar() {
        withAnimation(.snappy(duration: 0.25)) {
            columnVisibility = columnVisibility == .detailOnly ? .all : .detailOnly
        }
    }

    public func navigate(to target: GothamPage) {
        guard !busy else { return }
        page = target
        evidence = .null
        notice = ""
        directionIndex = 0
        data = .null
        expandedKey = ""
        error = ""
        clearFields()
        if target == .sql {
            field0 = GothamConstants.sqlPresets[0].sql
        } else if target == .plan {
            field1 = "Personal"
            field2 = "30"
        } else if target == .settings {
            refreshHostPermissions()
        }
        Task { await refresh() }
    }

    public func openDossier(id: UInt64) {
        guard !busy else { return }
        selectedEntityID = id
        navigate(to: .dossier)
    }

    public func clearFields() {
        field0 = ""
        field1 = ""
        field2 = ""
        field3 = ""
        field4 = ""
    }

    public func toggleExpanded(_ key: String) {
        evidence = .null
        if page == .inbox {
            field4 = ""
        }
        withAnimation(.snappy(duration: 0.25)) {
            expandedKey = (expandedKey == key) ? "" : key
        }
    }

    public func selectSqlPreset(_ index: Int) {
        guard !busy, GothamConstants.sqlPresets.indices.contains(index) else { return }
        field0 = GothamConstants.sqlPresets[index].sql
        Task { await refresh() }
    }

    public func shiftCalendar(days delta: Int64) {
        guard !busy else { return }
        calendarDayOffset += delta
        Task { await refresh() }
    }

    public func refresh() async {
        guard !busy else { return }
        switch page {
        case .inbox:
            await send(api: "intel", input: ["op": "overview"], reply: .replace)
        case .plan:
            await send(api: "plan", input: ["op": "read"], reply: .replace)
        case .events:
            let trimmedDays = field3.trimmingCharacters(in: .whitespacesAndNewlines)
            var startTS: Any = NSNull()
            if !trimmedDays.isEmpty {
                guard let days = Int64(trimmedDays), days >= 1, days <= 36500 else {
                    error = "Use a whole number of days from 1 to 36500."
                    return
                }
                startTS = nowProvider() - days * 86_400
            }
            await send(
                api: "intel",
                input: [
                    "op": "search",
                    "start_ts": startTS,
                    "query": optionalInput(field0),
                    "source": optionalInput(field1),
                    "kind": optionalInput(field2),
                    "limit": 100,
                ],
                reply: .replace
            )
        case .sql:
            await send(
                api: "intel",
                input: [
                    "op": "query_sql",
                    "sql": field0.trimmingCharacters(in: .whitespacesAndNewlines),
                    "limit": 100,
                ],
                reply: .replace
            )
        case .ontology:
            await send(
                api: "intel",
                input: [
                    "op": "list_entities",
                    "kind": optionalInput(field3),
                    "query": optionalInput(field0),
                    "limit": 100,
                ],
                reply: .replace
            )
        case .dossier:
            await send(
                api: "intel",
                input: [
                    "op": "get_entity",
                    "id_or_name": String(selectedEntityID),
                ],
                reply: .replace
            )
        case .calendar:
            let start = (nowProvider() / 86_400 + calendarDayOffset - 3) * 86_400
            calendarStart = start
            await send(
                api: "calendar",
                input: [
                    "op": "read",
                    "start": start,
                    "end": start + 604_800,
                ],
                reply: .replace
            )
        case .sleep, .meals:
            await send(api: "health", input: nil, reply: .replace)
        case .connectors:
            await send(api: "connectors", input: ["op": "list"], reply: .replace)
        case .settings:
            refreshHostPermissions()
            await send(api: "connectors", input: ["op": "list"], reply: .replace)
        }
    }

    public func submit() async {
        guard !busy else { return }
        let title = field0.trimmingCharacters(in: .whitespacesAndNewlines)
        switch page {
        case .inbox:
            guard !title.isEmpty else {
                error = "Enter a commitment."
                return
            }
            let dir = GothamConstants.directions[max(0, min(directionIndex, GothamConstants.directions.count - 1))]
            await send(
                api: "intel",
                input: [
                    "op": "record_commitment",
                    "statement": title,
                    "direction": dir,
                    "notes": optionalInput(field1),
                ],
                reply: .saved
            )
        case .plan:
            guard !title.isEmpty else {
                error = "Enter a task."
                return
            }
            let rev = data["plan"].number("revision")
            guard let minutes = UInt64(field2.trimmingCharacters(in: .whitespacesAndNewlines)),
                  minutes >= 1, minutes <= 1440
            else {
                error = "Choose 1 to 1440 minutes."
                return
            }
            let project = field1.trimmingCharacters(in: .whitespacesAndNewlines)
            await send(
                api: "plan",
                input: [
                    "op": "save",
                    "revision": rev,
                    "task": [
                        "title": title,
                        "project": project,
                        "minutes": minutes,
                        "notes": "",
                    ],
                ],
                reply: .saved
            )
        case .ontology:
            let name = field1.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !name.isEmpty else {
                error = "Enter an entity name."
                return
            }
            let kind = GothamConstants.entityKinds[max(0, min(entityKindIndex, GothamConstants.entityKinds.count - 1))]
            let aliases = field4
                .split(separator: ",")
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
            await send(
                api: "intel",
                input: [
                    "op": "upsert_entity",
                    "kind": kind,
                    "name": name,
                    "summary": optionalInput(field2),
                    "aliases": aliases,
                ],
                reply: .saved
            )
        case .dossier:
            guard let other = UInt64(field0.trimmingCharacters(in: .whitespacesAndNewlines)),
                  other != 0, other != selectedEntityID
            else {
                error = "Enter a different entity number."
                return
            }
            let relation = field1.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !relation.isEmpty else {
                error = "Enter a relationship."
                return
            }
            await send(
                api: "intel",
                input: [
                    "op": "link_entities",
                    "from_entity_id": selectedEntityID,
                    "to_entity_id": other,
                    "relation": relation,
                    "notes": optionalInput(field2),
                ],
                reply: .saved
            )
        default:
            await refresh()
        }
    }

    public func syncLocal() async {
        guard !busy else { return }
        notice = ""
        await send(
            api: "intel",
            input: ["op": "sync", "source": "all", "bootstrap_ontology": true],
            reply: .sync
        )
    }

    public func createBrief() async {
        guard !busy else { return }
        await send(
            api: "intel",
            input: ["op": "brief", "period_days": periodDays, "persist": true],
            reply: .reload
        )
    }

    public func updateCommitment(id: UInt64, status: String) async {
        guard !busy else { return }
        await send(
            api: "intel",
            input: ["op": "update_commitment", "id": id, "status": status],
            reply: .reload
        )
    }

    public func loadEvidence(idsJSON: String) async {
        guard !busy else { return }
        let ids: Any
        if let parsed = try? JSONSerialization.jsonObject(with: Data(idsJSON.utf8)) {
            ids = parsed
        } else {
            return
        }
        await send(api: "intel", input: ["op": "get_events", "ids": ids], reply: .evidence)
    }

    public func decisionAction(op: String, id: UInt64) async {
        guard !busy else { return }
        await send(
            api: "intel",
            input: ["op": op, "id": id, "feedback": optionalInput(field4)],
            reply: .reload
        )
    }

    public func taskAction(id: UInt64, action: String) async {
        guard !busy else { return }
        let rev = data["plan"].number("revision")
        await send(
            api: "plan",
            input: ["op": "action", "revision": rev, "id": id, "action": action],
            reply: .replace
        )
    }

    public func connectorAction(provider: String, op: String) async {
        guard !busy else { return }
        if op == "sync" {
            notice = ""
            await send(
                api: "connectors",
                input: ["op": "sync", "provider": provider],
                reply: .sync
            )
        } else {
            await send(
                api: "connectors",
                input: ["op": op, "provider": provider],
                reply: .reload
            )
        }
    }

    public func configureAndConnect(
        provider: String,
        clientID: String,
        clientSecret: String,
        startAuth: Bool
    ) async {
        guard !busy else { return }
        let trimmedID = clientID.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedID.isEmpty else {
            error = "Enter a Client ID."
            return
        }
        let trimmedSecret = clientSecret.trimmingCharacters(in: .whitespacesAndNewlines)
        var input: [String: Any] = [
            "op": "configure",
            "provider": provider,
            "client_id": trimmedID,
        ]
        if !trimmedSecret.isEmpty {
            input["client_secret"] = trimmedSecret
        }
        await send(api: "connectors", input: input, reply: .reload)
        if startAuth && error.isEmpty {
            await send(
                api: "connectors",
                input: ["op": "start_auth", "provider": provider],
                reply: .reload
            )
        }
    }

    public func setConnectorToken(
        provider: String,
        accessToken: String,
        accountLabel: String
    ) async {
        guard !busy else { return }
        let token = accessToken.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !token.isEmpty else {
            error = "Enter an access token."
            return
        }
        let label = accountLabel.trimmingCharacters(in: .whitespacesAndNewlines)
        var input: [String: Any] = [
            "op": "set_token",
            "provider": provider,
            "access_token": token,
        ]
        if !label.isEmpty {
            input["account_label"] = label
        }
        await send(api: "connectors", input: input, reply: .reload)
    }

    public func toggleLoginItem() {
        let enable = !loginState.isEnabled
        switch host.setLoginItem(enabled: enable) {
        case .success(let state):
            loginState = state
            error = ""
        case .failure(let err):
            loginState = host.loginItemStatus()
            error = err.message
        }
    }

    public func openAccessibilitySettings() {
        host.openAccessibilitySettings()
    }

    public func toggleCapture() async {
        guard !busy else { return }
        let action = captureEnabled ? "pause" : "start"
        await send(api: "activity", input: ["op": "change", "action": action], reply: .activity)
    }

    public func toggleTitles() async {
        guard !busy else { return }
        let action = captureTitles ? "titles-off" : "titles-on"
        await send(api: "activity", input: ["op": "change", "action": action], reply: .activity)
    }

    public func clearActivityHistory() async {
        guard !busy else { return }
        notice = "Cleared activity history."
        await send(api: "activity", input: ["op": "change", "action": "clear"], reply: .activity)
    }

    public func checkForUpdates() async {
        guard !busy else { return }
        updatesData = .null
        await send(api: "updates", input: ["op": "check"], reply: .updates)
    }

    public func openStoreUpdates() async {
        guard !busy else { return }
        guard updatesData.field("channel") == "nix", updatesData.bool("managed") else { return }
        await send(api: "updates", input: ["op": "store"], reply: .store)
    }

    public func installUpdate() async {
        guard !busy else { return }
        let version = updatesData.field("available")
        guard updatesData.field("channel") == "github", !version.isEmpty else { return }
        await send(api: "updates", input: ["op": "install", "version": version], reply: .install)
    }

    public func shutdown() async {
        guard !isShutDown else { return }
        isShutDown = true
        await worker.shutdown()
    }

    private func drainBackgroundQueue() async {
        guard !busy, !isShutDown else { return }
        if pendingActivityStatus {
            pendingActivityStatus = false
            await send(api: "activity", input: ["op": "status"], reply: .activity)
            return
        }
        if pendingTrayToggle {
            pendingTrayToggle = false
            let action = captureEnabled ? "pause" : "start"
            await send(api: "activity", input: ["op": "change", "action": action], reply: .activity)
            return
        }
        if pendingTraySync {
            pendingTraySync = false
            traySyncing = true
            syncTray()
            await send(
                api: "intel",
                input: ["op": "sync", "source": "all", "bootstrap_ontology": true],
                reply: .traySync
            )
            return
        }
        if let event = pendingSampleEvent {
            pendingSampleEvent = nil
            lastSampleAt = nowProvider()
            let sample: Any = captureEnabled ? host.sampleActivity(includeTitles: captureTitles) : NSNull()
            await send(api: "activity", input: ["op": "sample", "event": event, "sample": sample], reply: .activity)
        }
    }

    private func send(api: String, input: [String: Any]?, reply kind: ReplyKind) async {
        error = ""
        busy = true
        activeReply = kind
        syncTray()

        let requestData: Data
        do {
            requestData = try encodeRequestLine(api: api, input: input)
        } catch {
            busy = false
            if kind == .traySync { traySyncing = false }
            self.error = "Could not encode request."
            syncTray()
            return
        }

        let response: JSONValue
        do {
            response = try await worker.send(requestData)
        } catch {
            busy = false
            if kind == .traySync { traySyncing = false }
            if kind == .activity { captureFailed = true }
            self.error = error.localizedDescription
            syncTray()
            return
        }

        await receive(response, for: kind)
    }

    public func receive(_ reply: JSONValue, for kind: ReplyKind) async {
        busy = false
        let err = reply.field("error")
        if !err.isEmpty {
            if kind == .traySync { traySyncing = false }
            if kind == .activity { captureFailed = true }
            error = (err == "conflict")
                ? "The plan changed. Refresh before trying again."
                : err
            syncTray()
            return
        }

        let payload = reply["data"]
        if payload.isNull {
            if kind == .traySync { traySyncing = false }
            error = "Gotham returned an unreadable response."
            syncTray()
            return
        }

        switch kind {
        case .install:
            shouldRestart = payload.bool("restart")
            if shouldRestart {
                onRequestQuit?()
            }
        case .store:
            break
        case .activity:
            captureEnabled = payload.bool("enabled")
            captureTitles = payload.bool("titles")
            captureFailed = payload.bool("failed")
        case .traySync:
            traySyncing = false
            notice = formatSyncSummary(payload, listKey: "sync", nameKey: "source")
            if page != .settings {
                await refresh()
            }
        case .updates:
            updatesData = payload
        case .replace:
            data = payload
        case .evidence:
            evidence = payload
        case .saved, .reload, .sync:
            if kind == .saved {
                if page == .plan {
                    field0 = ""
                } else {
                    clearFields()
                    directionIndex = 0
                }
            }
            if kind == .sync {
                let isConnectors = (page == .connectors || page == .settings)
                let listKey = isConnectors ? "results" : "sync"
                let nameKey = isConnectors ? "provider" : "source"
                notice = formatSyncSummary(payload, listKey: listKey, nameKey: nameKey)
            }
            let reportID = payload.number("report_id")
            expandedKey = reportID > 0 ? "brief\(reportID)" : ""
            evidence = .null
            field4 = ""
            await refresh()
        }

        if page == .settings {
            titlesTrusted = host.titlesTrusted()
        }
        syncTray()
        if !busy {
            await drainBackgroundQueue()
        }
    }

    private func optionalInput(_ raw: String) -> Any {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? NSNull() : trimmed
    }

    private func formatSyncSummary(_ payload: JSONValue, listKey: String, nameKey: String) -> String {
        let results = payload.rows(listKey)
        var count: UInt64 = 0
        var errors: [String] = []
        for result in results {
            count += result.number("ingested")
            let err = result.field("error")
            if !err.isEmpty {
                errors.append("\(result.field(nameKey)) · \(err)")
            }
        }
        if errors.isEmpty {
            return "Imported \(count) events."
        }
        return (["Imported \(count) events."] + errors).joined(separator: "\n")
    }
}
