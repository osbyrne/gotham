import AppIntents
import AppKit
import SwiftUI
import WidgetKit

@main
struct GothamControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "dev.osbyrne.gotham.control") {
            ControlWidgetButton(action: OpenGotham()) {
                Label("Open Gotham", systemImage: "hourglass")
            }
        }
        .displayName("Open Gotham")
        .description("Show the Gotham window.")
    }
}

struct OpenGotham: AppIntent {
    static let title: LocalizedStringResource = "Open Gotham"

    @MainActor
    func perform() async throws -> some IntentResult {
        // Launch the containing app even when multiple builds are installed.
        let app = Bundle.main.bundleURL.deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        _ = try await NSWorkspace.shared.openApplication(at: app, configuration: .init())
        return .result()
    }
}
