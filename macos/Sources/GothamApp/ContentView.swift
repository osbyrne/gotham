import SwiftUI

struct ContentView: View {
    @Bindable var store: AppStore

    var body: some View {
        NavigationSplitView(columnVisibility: $store.columnVisibility) {
            sidebar
                .navigationSplitViewColumnWidth(min: 196, ideal: 216, max: 260)
        } detail: {
            ZStack {
                AmbientBackdrop()

                ScrollView {
                    VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
                        if !store.notice.isEmpty {
                            BannerView(text: store.notice, isError: false) {
                                store.notice = ""
                            }
                        }
                        if !store.error.isEmpty {
                            BannerView(text: store.error, isError: true) {
                                store.error = ""
                            }
                        }

                        pageContent
                    }
                    .padding(.horizontal, 28)
                    .padding(.vertical, 22)
                    .frame(maxWidth: 1080, alignment: .leading)
                    .frame(maxWidth: .infinity, alignment: .center)
                }
                .scrollEdgeEffectStyle(.soft, for: .all)
            }
            .navigationTitle(store.page.title)
            .navigationSubtitle(store.page.subtitle)
            .toolbar {
                ToolbarItemGroup(placement: .primaryAction) {
                    if store.busy {
                        ProgressView()
                            .controlSize(.small)
                            .help("Working…")
                    }

                    Button {
                        Task { await store.refresh() }
                    } label: {
                        Label("Refresh", systemImage: "arrow.clockwise")
                    }
                    .keyboardShortcut("r", modifiers: .command)
                    .disabled(store.busy)
                    .help("Refresh (⌘R)")
                }
            }
        }
        .preferredColorScheme(store.appearance.colorScheme)
    }

    private var sidebar: some View {
        let selectionBinding = Binding<GothamPage?>(
            get: {
                store.page == .settings || store.page == .connectors
                    ? nil
                    : store.page.sidebarSelection
            },
            set: { newPage in
                guard let newPage, newPage != store.page else {
                    return
                }
                store.navigate(to: newPage)
            }
        )

        return List(selection: selectionBinding) {
            Section("Workspace") {
                ForEach(GothamPage.workspacePages) { page in
                    sidebarRow(page)
                }
            }
            Section("Schedule & Health") {
                ForEach(GothamPage.schedulePages) { page in
                    sidebarRow(page)
                }
            }
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            HStack {
                let isSettings = store.page == .settings || store.page == .connectors
                Button {
                    store.navigate(to: .settings)
                } label: {
                    Image(systemName: isSettings ? "gearshape.fill" : "gearshape")
                        .font(.body)
                        .frame(width: 28, height: 28)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .glassEffect(
                    isSettings ? .regular.tint(.accentColor.opacity(0.28)).interactive() : .regular.interactive(),
                    in: Circle()
                )
                .accessibilityLabel("Settings")
                .help("Settings (⌃,)")
                .disabled(store.busy)

                Spacer()
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
        }
    }

    private func sidebarRow(_ page: GothamPage) -> some View {
        Label(page.title, systemImage: page.symbol)
            .tag(page)
    }

    @ViewBuilder
    private var pageContent: some View {
        switch store.page {
        case .inbox:
            InboxView(store: store)
        case .plan:
            PlanView(store: store)
        case .events:
            EventsView(store: store)
        case .sql:
            SqlView(store: store)
        case .ontology:
            OntologyView(store: store)
        case .dossier:
            DossierView(store: store)
        case .calendar:
            CalendarView(store: store)
        case .sleep:
            SleepView(store: store)
        case .meals:
            MealsView(store: store)
        case .connectors, .settings:
            SettingsView(store: store)
        }
    }
}
