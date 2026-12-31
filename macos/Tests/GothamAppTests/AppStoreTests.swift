import Foundation
import Testing
@testable import GothamApp

private final class MockWorker: WorkerTransport, @unchecked Sendable {
    private let lock = NSLock()
    var sentRequests: [JSONValue] = []
    var queuedReplies: [JSONValue] = []

    func enqueue(_ json: String) throws {
        let value = try JSONValue.decode(json)
        lock.withLock { queuedReplies.append(value) }
    }

    func send(_ line: Data) async throws -> JSONValue {
        let req = try JSONValue.decode(line)
        return lock.withLock {
            sentRequests.append(req)
            if !queuedReplies.isEmpty {
                return queuedReplies.removeFirst()
            }
            return .object(["data": .object([:])])
        }
    }

    func shutdown() async {}
}

private struct MockHost: HostServices {
    var login: LoginItemState = .disabled
    var trusted: Bool = false

    @MainActor func loginItemStatus() -> LoginItemState { login }
    @MainActor func setLoginItem(enabled: Bool) -> Result<LoginItemState, HostError> {
        .success(enabled ? .enabled : .disabled)
    }
    @MainActor func titlesTrusted() -> Bool { trusted }
    @MainActor func openAccessibilitySettings() {}
    @MainActor func sampleActivity(includeTitles: Bool) -> [String: String] {
        ["kind": "active", "app": "Xcode", "bundle": "com.apple.dt.Xcode", "title": includeTitles ? "Gotham" : ""]
    }
}

@MainActor
@Suite("AppStore protocol and state transitions")
struct AppStoreTests {
    @Test("rejected save preserves draft and successful save reloads")
    func commitmentSaveFlow() async throws {
        let worker = MockWorker()
        try worker.enqueue(#"{"error":"retry"}"#)
        try worker.enqueue(#"{"data":{"commitment_id":3}}"#)
        try worker.enqueue(#"{"data":{"commitments":[]}}"#)
        let store = AppStore(worker: worker, host: MockHost())

        let draft = "Call \"Sam\" about the café\nbefore Friday"
        store.field0 = draft
        await store.submit()
        #expect(store.error == "retry")
        #expect(store.field0 == draft)
        #expect(worker.sentRequests[0]["input"].field("statement") == draft)

        await store.submit()
        #expect(store.error.isEmpty)
        #expect(store.field0.isEmpty)
        #expect(worker.sentRequests.count == 3)
        #expect(worker.sentRequests[2]["input"].field("op") == "overview")
    }

    @Test("plan actions carry the displayed revision")
    func planActionRevision() async throws {
        let worker = MockWorker()
        let store = AppStore(worker: worker, host: MockHost())
        store.page = .plan
        await store.receive(try JSONValue.decode(#"{"data":{"plan":{"revision":28}}}"#), for: .replace)
        await store.taskAction(id: 13, action: "start")
        let input = worker.sentRequests.last!["input"]
        #expect(input.number("revision") == 28)
        #expect(input.number("id") == 13)
        #expect(input.field("action") == "start")
    }

    @Test("time filters validate before sending and SQL presets stay read-only")
    func validationAndSqlPresets() async throws {
        let worker = MockWorker()
        let store = AppStore(worker: worker, host: MockHost())
        store.page = .events
        store.nowProvider = { 1_800_000_000 }

        store.field3 = "-20"
        await store.refresh()
        #expect(!store.error.isEmpty)
        #expect(worker.sentRequests.isEmpty)

        store.field3 = "7"
        await store.refresh()
        let input = worker.sentRequests.last!["input"]
        #expect(input.int("start_ts") == 1_799_395_200)

        for preset in GothamConstants.sqlPresets {
            #expect(preset.sql.hasPrefix("SELECT "))
        }
    }

    @Test("evidence and sync replies preserve unsaved commitment draft")
    func evidenceAndSyncPreserveDraft() async throws {
        let worker = MockWorker()
        try worker.enqueue(#"{"data":{"events":[{"id":2}]}}"#)
        try worker.enqueue(#"{"data":{"sync":[{"source":"notes","error":"Unavailable"},{"source":"tasks","ingested":5}]}}"#)
        try worker.enqueue(#"{"data":{"stats":{"total":5}}}"#)
        let store = AppStore(worker: worker, host: MockHost())
        store.field0 = "Review launch"
        store.directionIndex = 2

        await store.loadEvidence(idsJSON: "[1,2]")
        #expect(store.evidence.rows("events").count == 1)

        await store.syncLocal()
        #expect(store.notice.contains("Unavailable"))
        #expect(store.notice.contains("5 events"))
        #expect(store.field0 == "Review launch")
        #expect(store.directionIndex == 2)
    }

    @Test("only managed Nix installs open store updates and never install directly")
    func nixUpdateGuards() async throws {
        let worker = MockWorker()
        let store = AppStore(worker: worker, host: MockHost())
        store.page = .settings
        await store.receive(try JSONValue.decode(#"{"data":{"channel":"nix","managed":false}}"#), for: .updates)
        await store.openStoreUpdates()
        #expect(worker.sentRequests.isEmpty)

        await store.receive(try JSONValue.decode(#"{"data":{"channel":"nix","managed":true}}"#), for: .updates)
        await store.installUpdate()
        #expect(worker.sentRequests.isEmpty)

        await store.openStoreUpdates()
        #expect(worker.sentRequests.last?["input"].field("op") == "store")
    }

    @Test("direct GitHub updates quit only after successful install")
    func githubUpdateFlow() async throws {
        let worker = MockWorker()
        var quitCalled = false
        let store = AppStore(worker: worker, host: MockHost())
        store.page = .settings
        store.onRequestQuit = { quitCalled = true }

        await store.receive(try JSONValue.decode(#"{"data":{"channel":"github","available":"1.2.3"}}"#), for: .updates)
        #expect(!store.shouldRestart)
        #expect(!quitCalled)

        try worker.enqueue(#"{"error":"Release changed"}"#)
        await store.installUpdate()
        #expect(!store.shouldRestart)
        #expect(!quitCalled)
        #expect(store.error == "Release changed")

        try worker.enqueue(#"{"data":{"restart":true}}"#)
        await store.installUpdate()
        #expect(store.shouldRestart)
        #expect(quitCalled)
    }

    @Test("activity replies update capture state without clearing active page data")
    func activityPreservesPageData() async throws {
        let worker = MockWorker()
        try worker.enqueue(#"{"data":{"enabled":true,"titles":false,"failed":false}}"#)
        let store = AppStore(worker: worker, host: MockHost())
        store.page = .settings
        await store.receive(try JSONValue.decode(#"{"data":{"channel":"github","current":"0.2.0"}}"#), for: .updates)

        await store.toggleCapture()
        #expect(store.captureEnabled)
        #expect(!store.captureTitles)
        #expect(!store.captureFailed)
        #expect(store.updatesData.field("channel") == "github")
    }

    @Test("connectors can be configured and connected from settings")
    func connectorConfigureAndToken() async throws {
        let worker = MockWorker()
        let store = AppStore(worker: worker, host: MockHost())
        store.page = .settings

        await store.setConnectorToken(provider: "github", accessToken: "ghp_test", accountLabel: "osbyrne")
        #expect(worker.sentRequests[0]["api"].stringValue == "connectors")
        #expect(worker.sentRequests[0]["input"].field("op") == "set_token")
        #expect(worker.sentRequests[0]["input"].field("provider") == "github")
        #expect(worker.sentRequests[0]["input"].field("access_token") == "ghp_test")

        await store.configureAndConnect(
            provider: "google",
            clientID: "cid-123",
            clientSecret: "",
            startAuth: true
        )
        let ops = worker.sentRequests.map { $0["input"].field("op") }
        #expect(ops.contains("configure"))
        #expect(ops.contains("start_auth"))
    }

    @Test("formatter helpers produce expected output")
    func formatters() {
        #expect(Formatters.duration(minutes: 59) == "59m")
        #expect(Formatters.duration(minutes: 480) == "8h 0m")
        #expect(Formatters.timestamp(0).isEmpty)
        #expect(Formatters.timestamp(1_700_000_000).contains("UTC"))
    }
}
