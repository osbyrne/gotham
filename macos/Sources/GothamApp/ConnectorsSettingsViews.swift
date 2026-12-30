import SwiftUI

struct ConnectorsView: View {
    @Bindable var store: AppStore

    var body: some View {
        let providers = store.data.rows("providers")
        let localSources = store.data.rows("local_sync_state")
        let cardPad: CGFloat = store.compactDensity ? 12 : 16

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 18, padding: cardPad) {
                HStack(spacing: 10) {
                    Image(systemName: "info.circle")
                        .foregroundStyle(.secondary)
                    Text("Connected sources sync into your local Gotham bucket. Configure OAuth client credentials via environment variables or the CLI.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }

            SectionHeader("Providers", count: providers.count, symbol: "link.circle")
            if providers.isEmpty {
                EmptyStateRow(symbol: "link", message: "No connectors configured.")
            } else {
                ForEach(Array(providers.enumerated()), id: \.offset) { _, item in
                    let provider = item.field("provider")
                    let connected = item.bool("connected")
                    let configured = item.bool("configured")
                    let count = item.number("event_count")
                    let account = item.field("account_label")
                    let subtitle = item.field("subtitle")
                    let lastError = item.field("last_error")

                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack(spacing: 10) {
                                Text(item.field("name"))
                                    .font(.headline)
                                StatusBadge(
                                    text: item.field("status"),
                                    tint: connected ? .green : (configured ? .orange : .secondary)
                                )
                                if !account.isEmpty {
                                    Text(account)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                Text("\(count) events")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)

                                if connected {
                                    Button("Sync") {
                                        Task { await store.connectorAction(provider: provider, op: "sync") }
                                    }
                                    .buttonStyle(.glassProminent)
                                    .controlSize(.small)
                                    .disabled(store.busy)

                                    Button("Disconnect") {
                                        Task { await store.connectorAction(provider: provider, op: "disconnect") }
                                    }
                                    .buttonStyle(.glass)
                                    .controlSize(.small)
                                    .disabled(store.busy)
                                } else if configured {
                                    Button("Connect") {
                                        Task { await store.connectorAction(provider: provider, op: "start_auth") }
                                    }
                                    .buttonStyle(.glassProminent)
                                    .controlSize(.small)
                                    .disabled(store.busy)
                                }
                            }

                            if !subtitle.isEmpty {
                                Text(subtitle)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                            if !lastError.isEmpty {
                                Text(lastError)
                                    .font(.caption)
                                    .foregroundStyle(.red)
                                    .textSelection(.enabled)
                            }
                        }
                    }
                }
            }

            SectionHeader("Local sources", count: localSources.count, symbol: "internaldrive")
            if localSources.isEmpty {
                EmptyStateRow(symbol: "internaldrive", message: "No local sync history yet.")
            } else {
                SurfaceCard(cornerRadius: 16, padding: cardPad) {
                    VStack(alignment: .leading, spacing: 10) {
                        ForEach(Array(localSources.enumerated()), id: \.offset) { index, item in
                            if index > 0 { Divider().opacity(0.35) }
                            HStack {
                                Text(item.field("source"))
                                    .font(.subheadline.weight(.medium))
                                Spacer()
                                Text(Formatters.timestamp(item.number("last_synced_at")))
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
        }
    }
}

struct SettingsView: View {
    @Bindable var store: AppStore
    @State private var confirmClearActivity = false

    var body: some View {
        let cardPad: CGFloat = store.compactDensity ? 14 : 18

        VStack(alignment: .leading, spacing: 16) {
            SectionHeader("Appearance", symbol: "paintpalette")
            SurfaceCard(cornerRadius: 18, padding: cardPad) {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Text("Theme")
                            .font(.subheadline.weight(.medium))
                        Spacer()
                        GlassPillPicker(
                            options: AppearanceMode.allCases,
                            selection: store.appearance,
                            label: { $0.label },
                            onSelect: { store.appearance = $0 }
                        )
                    }

                    Divider().opacity(0.35)

                    HStack {
                        Text("Density")
                            .font(.subheadline.weight(.medium))
                        Spacer()
                        GlassPillPicker(
                            options: [false, true],
                            selection: store.compactDensity,
                            label: { $0 ? "Compact" : "Comfortable" },
                            onSelect: { store.compactDensity = $0 }
                        )
                    }

                    Divider().opacity(0.35)

                    Text("Control B toggles the sidebar. Command R refreshes the active view. Closing the window leaves Gotham running in the menu bar.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }

            SectionHeader("Menu bar & activity capture", symbol: "eye")
            SurfaceCard(cornerRadius: 18, padding: cardPad) {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Open at login")
                                .font(.subheadline.weight(.medium))
                            Text(store.loginState.label)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button(store.loginState.isEnabled ? "Disable" : "Enable") {
                            store.toggleLoginItem()
                        }
                        .buttonStyle(.glass)
                    }

                    Divider().opacity(0.35)

                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Foreground activity")
                                .font(.subheadline.weight(.medium))
                            Text(store.captureStatusText)
                                .font(.caption)
                                .foregroundStyle(store.captureFailed ? .red : .secondary)
                        }
                        Spacer()
                        StatusBadge(
                            text: store.captureFailed ? "Error" : (store.captureEnabled ? "Recording" : "Paused"),
                            tint: store.captureFailed ? .red : (store.captureEnabled ? .green : .secondary)
                        )
                        if store.captureEnabled {
                            Button("Pause capture") {
                                Task { await store.toggleCapture() }
                            }
                            .buttonStyle(.glass)
                            .disabled(store.busy)
                        } else {
                            Button("Start capture") {
                                Task { await store.toggleCapture() }
                            }
                            .buttonStyle(.glassProminent)
                            .disabled(store.busy)
                        }
                    }

                    Divider().opacity(0.35)

                    HStack(spacing: 10) {
                        Button(store.captureTitles ? "Window titles: On" : "Window titles: Off") {
                            Task { await store.toggleTitles() }
                        }
                        .buttonStyle(.glass)
                        .disabled(store.busy)

                        if !store.titlesTrusted {
                            Button("Accessibility settings") {
                                store.openAccessibilitySettings()
                            }
                            .buttonStyle(.glass)
                        }

                        Spacer()

                        Button("Clear activity history", role: .destructive) {
                            confirmClearActivity = true
                        }
                        .buttonStyle(.glass)
                        .disabled(store.busy)
                    }

                    Divider().opacity(0.35)

                    Text("Chrome extension bridge (127.0.0.1:4782) and Android LAN endpoint (port 4784) run automatically while Gotham is open.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }

            SectionHeader("Software updates", symbol: "arrow.down.circle")
            updatesCard
        }
        .confirmationDialog(
            "Clear all recorded activity history?",
            isPresented: $confirmClearActivity,
            titleVisibility: .visible
        ) {
            Button("Clear activity history", role: .destructive) {
                Task { await store.clearActivityHistory() }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var updatesCard: some View {
        let current = store.data.field("current")
        let available = store.data.field("available")
        let channel = store.data.field("channel")
        let managed = store.data.bool("managed")

        return SurfaceCard(cornerRadius: 18, padding: store.compactDensity ? 14 : 18) {
            VStack(alignment: .leading, spacing: 12) {
                if store.busy && (store.activeReply == .install || store.activeReply == .replace) {
                    HStack(spacing: 10) {
                        ProgressView().controlSize(.small)
                        Text(store.activeReply == .install
                            ? "Downloading and verifying the update…"
                            : "Checking for updates…")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    if channel == "nix" {
                        if managed {
                            Text("Nix App Store manages Gotham \(current).")
                                .font(.subheadline)
                            Button("Open Nix App Store updates") {
                                Task { await store.openStoreUpdates() }
                            }
                            .buttonStyle(.glassProminent)
                        } else {
                            Text("Update Gotham \(current) through the Nix profile or flake that installed it.")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    } else if channel == "github" {
                        if available.isEmpty {
                            Text("Gotham \(current) is up to date.")
                                .font(.subheadline)
                        } else {
                            Text("Gotham \(available) is available. You have \(current).")
                                .font(.subheadline)
                            Button("Install \(available) and restart") {
                                Task { await store.installUpdate() }
                            }
                            .buttonStyle(.glassProminent)
                        }
                    }

                    Button("Check for updates") {
                        Task { await store.checkForUpdates() }
                    }
                    .buttonStyle(.glass)
                    .disabled(store.busy)
                }
            }
        }
    }
}
