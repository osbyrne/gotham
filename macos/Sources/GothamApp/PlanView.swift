import SwiftUI

struct PlanView: View {
    @Bindable var store: AppStore

    private var spacing: CGFloat { store.compactDensity ? 10 : 16 }
    private var cardPad: CGFloat { store.compactDensity ? 12 : 16 }

    var body: some View {
        let tasks = store.data.rows("tasks")

        VStack(alignment: .leading, spacing: spacing) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                HStack(spacing: 10) {
                    StyledTextField(
                        placeholder: "New task…",
                        text: $store.field0,
                        onSubmit: { Task { await store.submit() } }
                    )
                    StyledTextField(
                        placeholder: "Project",
                        text: $store.field1,
                        onSubmit: { Task { await store.submit() } }
                    )
                    .frame(maxWidth: 160)

                    StyledTextField(
                        placeholder: "Minutes",
                        text: $store.field2,
                        onSubmit: { Task { await store.submit() } }
                    )
                    .frame(maxWidth: 92)

                    Button("Add") {
                        Task { await store.submit() }
                    }
                    .buttonStyle(.glassProminent)
                    .disabled(store.busy)
                }
            }

            SectionHeader("Tasks", count: tasks.count, symbol: "checklist")

            if tasks.isEmpty {
                EmptyStateRow(symbol: "checkmark.circle", message: "No tasks in your plan yet.")
            } else {
                ForEach(Array(tasks.enumerated()), id: \.offset) { _, item in
                    let id = item.number("id")
                    let minutes = item.number("minutes")
                    let project = item.field("project")
                    let done = !item["done"].isNull
                    let later = item.number("later") == 1
                    let paused = item.number("paused") == 1
                    let started = !item["started"].isNull
                    let isDecision = item.number("decision") != 0
                    let reason = item.field("reason")

                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack(alignment: .firstTextBaseline, spacing: 10) {
                                Text(item.field("title"))
                                    .font(.headline)
                                    .strikethrough(done, color: .secondary)
                                    .foregroundStyle(done ? .secondary : .primary)
                                Spacer()
                                if done {
                                    StatusBadge(text: "Completed", tint: .green)
                                } else if later {
                                    StatusBadge(text: "Deferred", tint: .secondary)
                                } else if paused {
                                    StatusBadge(text: "Project paused", tint: .orange)
                                } else if started {
                                    StatusBadge(text: "Active", tint: .accentColor)
                                }
                            }

                            HStack(spacing: 8) {
                                StatusBadge(text: project.isEmpty ? "General" : project, tint: .accentColor)
                                Text("\(minutes) min")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                Spacer()

                                if done || later {
                                    Button("Restore") {
                                        Task { await store.taskAction(id: id, action: "restore") }
                                    }
                                    .buttonStyle(.glass)
                                    .controlSize(.small)
                                    .disabled(store.busy)
                                } else if !paused {
                                    Button(started ? "Pause" : "Start") {
                                        Task { await store.taskAction(id: id, action: started ? "pause" : "start") }
                                    }
                                    .buttonStyle(.glassProminent)
                                    .controlSize(.small)
                                    .disabled(store.busy)

                                    Button("Later") {
                                        Task { await store.taskAction(id: id, action: "later") }
                                    }
                                    .buttonStyle(.glass)
                                    .controlSize(.small)
                                    .disabled(store.busy)

                                    if !isDecision {
                                        Button("Done") {
                                            Task { await store.taskAction(id: id, action: "done") }
                                        }
                                        .buttonStyle(.glass)
                                        .controlSize(.small)
                                        .disabled(store.busy)
                                    }
                                }
                            }

                            if !done && !store.compactDensity && !reason.isEmpty {
                                Text(reason)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
        }
    }
}
