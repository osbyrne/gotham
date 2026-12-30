import SwiftUI

struct EventsView: View {
    @Bindable var store: AppStore

    var body: some View {
        let cardPad: CGFloat = store.compactDensity ? 12 : 16
        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                HStack(spacing: 10) {
                    StyledTextField(
                        placeholder: "Full-text search…",
                        text: $store.field0,
                        onSubmit: { Task { await store.submit() } }
                    )
                    StyledTextField(
                        placeholder: "Source",
                        text: $store.field1,
                        onSubmit: { Task { await store.submit() } }
                    )
                    .frame(maxWidth: 130)
                    StyledTextField(
                        placeholder: "Kind",
                        text: $store.field2,
                        onSubmit: { Task { await store.submit() } }
                    )
                    .frame(maxWidth: 120)
                    StyledTextField(
                        placeholder: "Days",
                        text: $store.field3,
                        onSubmit: { Task { await store.submit() } }
                    )
                    .frame(maxWidth: 80)

                    Button("Search") {
                        Task { await store.submit() }
                    }
                    .buttonStyle(.glassProminent)
                    .disabled(store.busy)

                    Button {
                        store.navigate(to: .sql)
                    } label: {
                        Label("SQL", systemImage: "terminal")
                    }
                    .buttonStyle(.glass)
                    .disabled(store.busy)
                }
            }

            EventListSection(store: store, events: store.data.rows("events"))
        }
    }
}

struct EventListSection: View {
    @Bindable var store: AppStore
    let events: [JSONValue]

    var body: some View {
        let cardPad: CGFloat = store.compactDensity ? 12 : 14
        VStack(alignment: .leading, spacing: store.compactDensity ? 8 : 10) {
            SectionHeader("Events", count: events.count, symbol: "list.bullet.rectangle")
            if events.isEmpty {
                EmptyStateRow(symbol: "magnifyingglass", message: "No matching events.")
            } else {
                ForEach(Array(events.enumerated()), id: \.offset) { _, item in
                    let id = item.number("id")
                    let key = "event\(id)"
                    let isExpanded = store.expandedKey == key
                    SurfaceCard(cornerRadius: 15, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack(spacing: 8) {
                                Text("#\(id)")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                StatusBadge(text: item.field("source"), tint: .accentColor)
                                Text(item.field("kind"))
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                Spacer()
                                Text(Formatters.timestamp(item.number("occurred_at")))
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                Button(isExpanded ? "Hide" : "Details") {
                                    store.toggleExpanded(key)
                                }
                                .buttonStyle(.glass)
                                .controlSize(.small)
                            }

                            let title = item.field("title")
                            if !title.isEmpty {
                                Text(title)
                                    .font(.body)
                                    .textSelection(.enabled)
                            }

                            if isExpanded {
                                Divider().opacity(0.4)
                                let bodyText = item.field("body")
                                if !bodyText.isEmpty {
                                    Text(bodyText)
                                        .font(.subheadline)
                                        .foregroundStyle(.secondary)
                                        .textSelection(.enabled)
                                }
                                let payload = item.prettyField("payload")
                                if !payload.isEmpty {
                                    CodeBlockView(text: payload)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

struct SqlView: View {
    @Bindable var store: AppStore

    var body: some View {
        let columns = store.data.rows("columns").map(\.displayString)
        let rows = store.data.rows("rows")
        let truncated = store.data.bool("truncated")
        let cardPad: CGFloat = store.compactDensity ? 12 : 16

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                VStack(alignment: .leading, spacing: 12) {
                    HStack(alignment: .top, spacing: 10) {
                        TextField("SELECT …", text: $store.field0, axis: .vertical)
                            .lineLimit(2...6)
                            .font(.system(.body, design: .monospaced))
                            .textFieldStyle(.plain)
                            .padding(10)
                            .background(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .fill(.primary.opacity(0.06))
                            )

                        VStack(spacing: 8) {
                            Button("Run") {
                                Task { await store.submit() }
                            }
                            .buttonStyle(.glassProminent)
                            .disabled(store.busy)

                            Button {
                                store.navigate(to: .events)
                            } label: {
                                Label("Events", systemImage: "list.bullet")
                            }
                            .buttonStyle(.glass)
                            .disabled(store.busy)
                        }
                    }

                    GlassEffectContainer(spacing: 6) {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach(Array(GothamConstants.sqlPresets.enumerated()), id: \.offset) { index, preset in
                                    Button(preset.label) {
                                        store.selectSqlPreset(index)
                                    }
                                    .buttonStyle(.glass)
                                    .controlSize(.small)
                                    .disabled(store.busy)
                                }
                            }
                        }
                    }
                }
            }

            SectionHeader("Results", count: rows.count, symbol: "tablecells")

            if truncated {
                Text("Showing the first 100 rows.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            if rows.isEmpty {
                EmptyStateRow(symbol: "tablecells", message: "No rows returned.")
            } else {
                SurfaceCard(cornerRadius: 16, padding: 0) {
                    ScrollView(.horizontal, showsIndicators: true) {
                        Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
                            GridRow {
                                ForEach(Array(columns.enumerated()), id: \.offset) { _, col in
                                    Text(col)
                                        .font(.system(.caption, design: .monospaced).weight(.semibold))
                                        .foregroundStyle(.secondary)
                                        .padding(.horizontal, 14)
                                        .padding(.vertical, 10)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                }
                            }
                            .background(.primary.opacity(0.05))

                            Divider()

                            ForEach(Array(rows.enumerated()), id: \.offset) { rowIndex, row in
                                GridRow {
                                    ForEach(Array(columns.indices), id: \.self) { colIndex in
                                        let cell = row[colIndex]
                                        let text = cell.isNull ? "null" : cell.displayString
                                        Text(text)
                                            .font(.system(.caption, design: .monospaced))
                                            .foregroundStyle(cell.isNull ? .tertiary : .primary)
                                            .textSelection(.enabled)
                                            .padding(.horizontal, 14)
                                            .padding(.vertical, store.compactDensity ? 6 : 9)
                                            .frame(maxWidth: 340, alignment: .leading)
                                    }
                                }
                                .background(rowIndex % 2 == 1 ? Color.primary.opacity(0.025) : Color.clear)
                            }
                        }
                    }
                }
            }
        }
    }
}
