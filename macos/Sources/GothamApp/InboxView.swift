import SwiftUI

struct InboxView: View {
    @Bindable var store: AppStore

    private var spacing: CGFloat { store.compactDensity ? 10 : 16 }
    private var cardPad: CGFloat { store.compactDensity ? 12 : 16 }

    var body: some View {
        VStack(alignment: .leading, spacing: spacing) {
            overviewBar
            proposedDecisionsSection
            commitmentComposer
            CommitmentsSection(store: store, data: store.data, compact: store.compactDensity)
            briefsSection
            recentDecisionsSection
        }
    }

    private var overviewBar: some View {
        let stats = store.data["stats"]
        let total = stats.number("total")
        let latest = Formatters.timestamp(stats.number("latest"))

        return GlassPanel(cornerRadius: 20, padding: cardPad) {
            HStack(spacing: 14) {
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text("\(total)")
                            .font(.system(size: 28, weight: .semibold, design: .rounded).monospacedDigit())
                        Text("events")
                            .font(.headline)
                            .foregroundStyle(.secondary)
                    }
                    if !latest.isEmpty {
                        Text("Latest · \(latest)")
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                    }
                }

                Spacer(minLength: 12)

                GlassEffectContainer(spacing: 8) {
                    HStack(spacing: 8) {
                        Button {
                            Task { await store.syncLocal() }
                        } label: {
                            Label("Sync local data", systemImage: "arrow.triangle.2.circlepath")
                        }
                        .buttonStyle(.glass)
                        .disabled(store.busy)

                        GlassPillPicker(
                            options: GothamConstants.periods,
                            selection: store.periodDays,
                            label: { $0 == 1 ? "1d" : "\($0)d" },
                            onSelect: { store.periodDays = $0 }
                        )

                        Button {
                            Task { await store.createBrief() }
                        } label: {
                            Label("Create brief", systemImage: "doc.text.magnifyingglass")
                        }
                        .buttonStyle(.glassProminent)
                        .disabled(store.busy)
                    }
                }
            }
        }
    }

    private var commitmentComposer: some View {
        GlassPanel(cornerRadius: 18, padding: cardPad) {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 10) {
                    StyledTextField(
                        placeholder: "New commitment…",
                        text: $store.field0,
                        onSubmit: { Task { await store.submit() } }
                    )

                    Button("Add") {
                        Task { await store.submit() }
                    }
                    .buttonStyle(.glassProminent)
                    .disabled(store.busy)
                }

                if !store.field0.isEmpty {
                    HStack(spacing: 10) {
                        GlassPillPicker(
                            options: Array(0..<GothamConstants.directions.count),
                            selection: store.directionIndex,
                            label: { GothamConstants.directions[$0].capitalized },
                            onSelect: { store.directionIndex = $0 }
                        )

                        StyledTextField(
                            placeholder: "Notes (optional)",
                            text: $store.field1,
                            onSubmit: { Task { await store.submit() } }
                        )
                    }
                    .transition(.move(edge: .top).combined(with: .opacity))
                }
            }
            .animation(.snappy(duration: 0.22), value: store.field0.isEmpty)
        }
    }

    private var proposedDecisionsSection: some View {
        let items = store.data.rows("proposed")
        return VStack(alignment: .leading, spacing: store.compactDensity ? 8 : 10) {
            SectionHeader("Proposed decisions", count: items.count, symbol: "sparkles")
            if items.isEmpty {
                EmptyStateRow(symbol: "checkmark.seal", message: "No decisions waiting for approval.")
            } else {
                ForEach(Array(items.enumerated()), id: \.offset) { _, decision in
                    DecisionCard(store: store, decision: decision, pending: true)
                }
            }
        }
    }

    private var briefsSection: some View {
        let reports = store.data.rows("reports")
        return VStack(alignment: .leading, spacing: store.compactDensity ? 8 : 10) {
            SectionHeader("Briefs", count: reports.count, symbol: "doc.richtext")
            if reports.isEmpty {
                EmptyStateRow(symbol: "doc.text", message: "No briefs generated yet.")
            } else {
                ForEach(Array(reports.enumerated()), id: \.offset) { _, report in
                    let id = report.number("id")
                    let key = "brief\(id)"
                    let isExpanded = store.expandedKey == key
                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 10) {
                                Button {
                                    store.toggleExpanded(key)
                                } label: {
                                    HStack(spacing: 8) {
                                        Image(systemName: isExpanded ? "chevron.down" : "chevron.right")
                                            .font(.caption.weight(.semibold))
                                            .foregroundStyle(.secondary)
                                        Text(report.field("title").isEmpty ? "Brief #\(id)" : report.field("title"))
                                            .font(.headline)
                                    }
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)

                                Spacer()
                                Text(Formatters.timestamp(report.number("created_at")))
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                            }

                            if isExpanded {
                                Divider().opacity(0.4)
                                Text(Formatters.markdown(report.field("summary_md")))
                                    .font(.body)
                                    .textSelection(.enabled)
                                    .lineSpacing(3)
                            }
                        }
                    }
                }
            }
        }
    }

    private var recentDecisionsSection: some View {
        let items = store.data.rows("recent_decisions").filter { $0.field("status") != "proposed" }
        return VStack(alignment: .leading, spacing: store.compactDensity ? 8 : 10) {
            SectionHeader("Recent decisions", count: items.count, symbol: "clock.arrow.circlepath")
            if items.isEmpty {
                EmptyStateRow(symbol: "tray", message: "No recent decisions yet.")
            } else {
                ForEach(Array(items.enumerated()), id: \.offset) { _, decision in
                    DecisionCard(store: store, decision: decision, pending: false)
                }
            }
        }
    }
}

private struct DecisionCard: View {
    @Bindable var store: AppStore
    let decision: JSONValue
    let pending: Bool

    var body: some View {
        let id = decision.number("id")
        let key = "decision\(id)"
        let status = decision.field("status")
        let isExpanded = store.expandedKey == key
        let evidenceJSON = decision.field("evidence_event_ids")
        let canUndo = !pending && status == "executed" && !decision["undo"].isNull

        SurfaceCard(cornerRadius: 16, padding: store.compactDensity ? 12 : 16) {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 10) {
                    Text(decision.field("action_type"))
                        .font(.headline)

                    StatusBadge(text: status, tint: badgeTint(for: status))

                    Spacer()

                    Button(isExpanded ? "Close" : "Review") {
                        store.toggleExpanded(key)
                    }
                    .buttonStyle(.glass)
                }

                let rationale = decision.field("rationale")
                if !rationale.isEmpty {
                    Text(rationale)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                }

                if isExpanded {
                    Divider().opacity(0.4)

                    let args = decision.prettyField("args")
                    if !args.isEmpty {
                        CodeBlockView(text: args)
                    }

                    let feedback = decision.field("feedback")
                    if !feedback.isEmpty {
                        Text("Feedback: \(feedback)")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .textSelection(.enabled)
                    }

                    if !evidenceJSON.isEmpty && evidenceJSON != "[]" {
                        if store.evidence.isNull {
                            Button {
                                Task { await store.loadEvidence(idsJSON: evidenceJSON) }
                            } label: {
                                Label("Show evidence", systemImage: "magnifyingglass")
                            }
                            .buttonStyle(.glass)
                            .disabled(store.busy)
                        } else {
                            let events = store.evidence.rows("events")
                            VStack(alignment: .leading, spacing: 8) {
                                Text("Evidence (\(events.count))")
                                    .font(.subheadline.weight(.semibold))
                                ForEach(Array(events.enumerated()), id: \.offset) { _, event in
                                    VStack(alignment: .leading, spacing: 4) {
                                        Text(Formatters.timestamp(event.number("occurred_at")))
                                            .font(.caption.monospacedDigit())
                                            .foregroundStyle(.secondary)
                                        if !event.field("title").isEmpty {
                                            Text(event.field("title"))
                                                .font(.subheadline.weight(.medium))
                                        }
                                        if !event.field("body").isEmpty {
                                            Text(event.field("body"))
                                                .font(.caption)
                                                .foregroundStyle(.secondary)
                                                .textSelection(.enabled)
                                        }
                                    }
                                    .padding(10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(
                                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                                            .fill(.primary.opacity(0.04))
                                    )
                                }
                            }
                        }
                    }

                    if pending || canUndo {
                        StyledTextField(placeholder: "Optional feedback", text: $store.field4)
                        HStack(spacing: 8) {
                            if pending {
                                Button("Approve") {
                                    Task { await store.decisionAction(op: "approve_decision", id: id) }
                                }
                                .buttonStyle(.glassProminent)
                                .disabled(store.busy)

                                Button("Reject") {
                                    Task { await store.decisionAction(op: "reject_decision", id: id) }
                                }
                                .buttonStyle(.glass)
                                .disabled(store.busy)
                            } else {
                                Button("Undo") {
                                    Task { await store.decisionAction(op: "undo_decision", id: id) }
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

    private func badgeTint(for status: String) -> Color {
        switch status {
        case "proposed": return .orange
        case "executed", "approved": return .green
        case "rejected": return .red
        default: return .secondary
        }
    }
}

struct CommitmentsSection: View {
    @Bindable var store: AppStore
    let data: JSONValue
    let compact: Bool

    var body: some View {
        let items = data.rows("commitments")
        VStack(alignment: .leading, spacing: compact ? 8 : 10) {
            SectionHeader("Commitments", count: items.count, symbol: "checkmark.circle")
            if items.isEmpty {
                EmptyStateRow(symbol: "tray", message: "No commitments recorded.")
            } else {
                ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                    let id = item.number("id")
                    let status = item.field("status")
                    let notes = item.field("notes")
                    let due = Formatters.timestamp(item.number("due_at"))
                    SurfaceCard(cornerRadius: 16, padding: compact ? 12 : 16) {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(item.field("statement"))
                                .font(.body.weight(.medium))
                                .textSelection(.enabled)

                            if !notes.isEmpty {
                                Text(notes)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                                    .textSelection(.enabled)
                            }

                            HStack(spacing: 8) {
                                StatusBadge(text: item.field("direction"), tint: .accentColor)
                                if !due.isEmpty {
                                    Text(due)
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                if status == "open" {
                                    Button("Done") {
                                        Task { await store.updateCommitment(id: id, status: "done") }
                                    }
                                    .buttonStyle(.glassProminent)
                                    .controlSize(.small)
                                    .disabled(store.busy)

                                    Button("Cancel") {
                                        Task { await store.updateCommitment(id: id, status: "cancelled") }
                                    }
                                    .buttonStyle(.glass)
                                    .controlSize(.small)
                                    .disabled(store.busy)
                                } else {
                                    StatusBadge(text: status, tint: status == "done" ? .green : .secondary)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
