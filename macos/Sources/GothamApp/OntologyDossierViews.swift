import SwiftUI

struct OntologyView: View {
    @Bindable var store: AppStore

    var body: some View {
        let cardPad: CGFloat = store.compactDensity ? 12 : 16
        let entities = store.data.rows("entities")

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                VStack(alignment: .leading, spacing: 12) {
                    HStack(spacing: 10) {
                        StyledTextField(
                            placeholder: "Find an entity…",
                            text: $store.field0,
                            onSubmit: { Task { await store.refresh() } }
                        )
                        StyledTextField(
                            placeholder: "Kind",
                            text: $store.field3,
                            onSubmit: { Task { await store.refresh() } }
                        )
                        .frame(maxWidth: 140)

                        Button("Search") {
                            Task { await store.refresh() }
                        }
                        .buttonStyle(.glassProminent)
                        .disabled(store.busy)

                        Button(store.expandedKey == "edit" ? "Close" : "Add or update") {
                            store.toggleExpanded("edit")
                        }
                        .buttonStyle(.glass)
                        .disabled(store.busy)
                    }

                    if store.expandedKey == "edit" {
                        Divider().opacity(0.4)

                        ScrollView(.horizontal, showsIndicators: false) {
                            GlassPillPicker(
                                options: Array(0..<GothamConstants.entityKinds.count),
                                selection: store.entityKindIndex,
                                label: { GothamConstants.entityKinds[$0].capitalized },
                                onSelect: { store.entityKindIndex = $0 }
                            )
                        }

                        HStack(spacing: 10) {
                            StyledTextField(
                                placeholder: "Name",
                                text: $store.field1,
                                onSubmit: { Task { await store.submit() } }
                            )
                            StyledTextField(
                                placeholder: "Summary",
                                text: $store.field2,
                                onSubmit: { Task { await store.submit() } }
                            )
                            StyledTextField(
                                placeholder: "Aliases (comma separated)",
                                text: $store.field4,
                                onSubmit: { Task { await store.submit() } }
                            )
                            Button("Save") {
                                Task { await store.submit() }
                            }
                            .buttonStyle(.glassProminent)
                            .disabled(store.busy)
                        }
                    }
                }
            }

            SectionHeader("Entities", count: entities.count, symbol: "point.3.connected.trianglepath.dotted")

            if entities.isEmpty {
                EmptyStateRow(symbol: "person.2", message: "No entities found.")
            } else {
                ForEach(Array(entities.enumerated()), id: \.offset) { _, item in
                    let id = item.number("id")
                    let eventCount = item.number("event_count")
                    let summary = item.field("summary")
                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 10) {
                                Text("#\(id)")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                Text(item.field("name"))
                                    .font(.headline)
                                StatusBadge(text: item.field("kind"), tint: .accentColor)
                                Spacer()
                                Text("\(eventCount) events")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                Button("Open") {
                                    store.openDossier(id: id)
                                }
                                .buttonStyle(.glass)
                                .controlSize(.small)
                                .disabled(store.busy)
                            }
                            if !store.compactDensity && !summary.isEmpty {
                                Text(summary)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(3)
                            }
                        }
                    }
                }
            }
        }
    }
}

struct DossierView: View {
    @Bindable var store: AppStore

    var body: some View {
        let entity = store.data["entity"]
        let summary = entity.field("summary")
        let cardPad: CGFloat = store.compactDensity ? 12 : 16

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                VStack(alignment: .leading, spacing: 10) {
                    HStack(spacing: 10) {
                        Button {
                            store.navigate(to: .ontology)
                        } label: {
                            Label("All entities", systemImage: "chevron.left")
                        }
                        .buttonStyle(.glass)
                        .disabled(store.busy)

                        Text("#\(store.selectedEntityID)")
                            .font(.subheadline.monospacedDigit())
                            .foregroundStyle(.secondary)

                        Text(entity.field("name"))
                            .font(.title2.weight(.semibold))

                        if !entity.field("kind").isEmpty {
                            StatusBadge(text: entity.field("kind"), tint: .accentColor)
                        }

                        Spacer()
                    }

                    if !summary.isEmpty {
                        Text(summary)
                            .font(.body)
                            .foregroundStyle(.secondary)
                            .textSelection(.enabled)
                    }
                }
            }

            SurfaceCard(cornerRadius: 16, padding: cardPad) {
                HStack(spacing: 10) {
                    StyledTextField(
                        placeholder: "Target entity #",
                        text: $store.field0,
                        onSubmit: { Task { await store.submit() } }
                    )
                    .frame(maxWidth: 140)
                    StyledTextField(
                        placeholder: "Relationship",
                        text: $store.field1,
                        onSubmit: { Task { await store.submit() } }
                    )
                    StyledTextField(
                        placeholder: "Notes (optional)",
                        text: $store.field2,
                        onSubmit: { Task { await store.submit() } }
                    )
                    Button("Link") {
                        Task { await store.submit() }
                    }
                    .buttonStyle(.glassProminent)
                    .disabled(store.busy)
                }
            }

            EdgeSection(
                store: store,
                title: "Outgoing",
                edges: store.data.rows("outgoing_edges"),
                outgoing: true
            )
            EdgeSection(
                store: store,
                title: "Incoming",
                edges: store.data.rows("incoming_edges"),
                outgoing: false
            )
            CommitmentsSection(store: store, data: store.data, compact: store.compactDensity)
            EventListSection(store: store, events: store.data.rows("recent_events"))
        }
    }
}

private struct EdgeSection: View {
    @Bindable var store: AppStore
    let title: String
    let edges: [JSONValue]
    let outgoing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeader(title, count: edges.count, symbol: outgoing ? "arrow.up.right" : "arrow.down.left")
            if edges.isEmpty {
                EmptyStateRow(symbol: "link", message: "No \(title.lowercased()) relationships.")
            } else {
                GlassEffectContainer(spacing: 8) {
                    FlowLayout(spacing: 8) {
                        ForEach(Array(edges.enumerated()), id: \.offset) { _, edge in
                            let relation = edge.field("relation")
                            let targetID = edge.number(outgoing ? "to_entity_id" : "from_entity_id")
                            let targetName = edge.field(outgoing ? "to_name" : "from_name")
                            Button {
                                store.openDossier(id: targetID)
                            } label: {
                                HStack(spacing: 6) {
                                    Text(relation)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                    Text("#\(targetID) \(targetName)")
                                        .font(.subheadline.weight(.medium))
                                }
                            }
                            .buttonStyle(.glass)
                            .disabled(store.busy)
                        }
                    }
                }
            }
        }
    }
}

/// Simple wrapping horizontal layout for relationship chips.
private struct FlowLayout: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let maxWidth = proposal.width ?? .infinity
        var x: CGFloat = 0
        var y: CGFloat = 0
        var rowHeight: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > maxWidth {
                x = 0
                y += rowHeight + spacing
                rowHeight = 0
            }
            x += size.width + spacing
            rowHeight = max(rowHeight, size.height)
        }
        return CGSize(width: maxWidth.isFinite ? maxWidth : x, height: y + rowHeight)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        var y = bounds.minY
        var rowHeight: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > bounds.minX && x + size.width > bounds.maxX {
                x = bounds.minX
                y += rowHeight + spacing
                rowHeight = 0
            }
            subview.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(size))
            x += size.width + spacing
            rowHeight = max(rowHeight, size.height)
        }
    }
}
