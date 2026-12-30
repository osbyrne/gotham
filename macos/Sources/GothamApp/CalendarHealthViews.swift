import SwiftUI

struct CalendarView: View {
    @Bindable var store: AppStore

    var body: some View {
        let start = store.calendarStart > 0 ? UInt64(store.calendarStart) : 0
        let first = Formatters.timestamp(start)
        let last = start > 0 ? Formatters.timestamp(start + 604_800) : ""
        let focus = store.data["active_focus"]
        let entries = store.data.rows("entries")
        let samples = store.data.rows("browser_samples")
        let hostCounts = aggregateHosts(samples)
        let maxMinutes = hostCounts.first?.minutes ?? 1
        let cardPad: CGFloat = store.compactDensity ? 12 : 16

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                HStack(spacing: 12) {
                    Button {
                        store.shiftCalendar(days: -7)
                    } label: {
                        Label("Previous", systemImage: "chevron.left")
                    }
                    .buttonStyle(.glass)
                    .disabled(store.busy)

                    Spacer()

                    Text(first.isEmpty ? "Current week" : "\(first)  –  \(last)")
                        .font(.headline.monospacedDigit())

                    Spacer()

                    Button {
                        store.shiftCalendar(days: 7)
                    } label: {
                        Label("Next", systemImage: "chevron.right")
                    }
                    .buttonStyle(.glass)
                    .disabled(store.busy)
                }
            }

            if !focus.isNull {
                SurfaceCard(cornerRadius: 16, padding: cardPad) {
                    HStack(spacing: 10) {
                        Image(systemName: "scope")
                            .font(.title3)
                            .foregroundStyle(.tint)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("In focus")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                            Text(focus.field("title"))
                                .font(.headline)
                        }
                        Spacer()
                    }
                }
            }

            SectionHeader("Calendar entries", count: entries.count, symbol: "calendar")
            if entries.isEmpty {
                EmptyStateRow(symbol: "calendar", message: "No calendar entries in this range.")
            } else {
                ForEach(Array(entries.enumerated()), id: \.offset) { _, item in
                    let begin = Formatters.timestamp(item.number("start_ts"))
                    let end = Formatters.timestamp(item.number("end_ts"))
                    let category = item.field("category")
                    let notes = item.field("notes")
                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 8) {
                                Text("\(begin)  –  \(end)")
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                Spacer()
                                if !category.isEmpty {
                                    StatusBadge(text: category, tint: .accentColor)
                                }
                            }
                            Text(item.field("title"))
                                .font(.headline)
                            if !notes.isEmpty {
                                Text(notes)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }

            SectionHeader("Browser minutes", count: samples.count, symbol: "globe")
            if hostCounts.isEmpty {
                EmptyStateRow(symbol: "globe", message: "No browser activity samples in this range.")
            } else {
                SurfaceCard(cornerRadius: 16, padding: cardPad) {
                    VStack(alignment: .leading, spacing: 10) {
                        ForEach(hostCounts, id: \.host) { item in
                            VStack(alignment: .leading, spacing: 4) {
                                HStack {
                                    Text(item.host)
                                        .font(.subheadline.weight(.medium))
                                    Spacer()
                                    Text(Formatters.duration(minutes: item.minutes))
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(.secondary)
                                }
                                GeometryReader { geo in
                                    let ratio = CGFloat(item.minutes) / CGFloat(max(1, maxMinutes))
                                    ZStack(alignment: .leading) {
                                        Capsule().fill(.primary.opacity(0.08))
                                        Capsule()
                                            .fill(Color.accentColor.opacity(0.75))
                                            .frame(width: max(6, geo.size.width * ratio))
                                    }
                                }
                                .frame(height: 6)
                            }
                        }
                    }
                }
            }
        }
    }

    private func aggregateHosts(_ samples: [JSONValue]) -> [(host: String, minutes: UInt64)] {
        var counts: [String: UInt64] = [:]
        for sample in samples {
            let host = sample.field("host")
            guard !host.isEmpty else { continue }
            counts[host, default: 0] += 1
        }
        return counts
            .map { (host: $0.key, minutes: $0.value) }
            .sorted { $0.minutes != $1.minutes ? $0.minutes > $1.minutes : $0.host < $1.host }
    }
}

struct SleepView: View {
    @Bindable var store: AppStore

    var body: some View {
        let schedule = store.data["sleep_schedule"]
        let sessions = store.data.rows("sleep_sessions")
        let cardPad: CGFloat = store.compactDensity ? 12 : 16

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            if schedule.number("sample_count") > 0 {
                GlassPanel(cornerRadius: 20, padding: cardPad) {
                    HStack(spacing: 24) {
                        Label {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Typical sleep")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(.secondary)
                                Text("\(schedule.field("typical_bedtime")) – \(schedule.field("typical_wake_time"))")
                                    .font(.title3.weight(.semibold).monospacedDigit())
                            }
                        } icon: {
                            Image(systemName: "moon.stars.fill")
                                .font(.title2)
                                .foregroundStyle(.indigo)
                        }

                        Spacer()

                        VStack(alignment: .trailing, spacing: 2) {
                            Text("Average duration")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                            Text(Formatters.duration(minutes: schedule.number("avg_duration_minutes")))
                                .font(.title3.weight(.semibold).monospacedDigit())
                        }
                    }
                }
            }

            SectionHeader("Sleep sessions", count: sessions.count, symbol: "bed.double")
            if sessions.isEmpty {
                EmptyStateRow(symbol: "moon.zzz", message: "No sleep sessions recorded.")
            } else {
                ForEach(Array(sessions.enumerated()), id: \.offset) { _, item in
                    let bpm = item.field("avg_breathing_bpm")
                    let notes = item.field("notes")
                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(alignment: .firstTextBaseline) {
                                Text(Formatters.duration(minutes: item.number("duration_minutes")))
                                    .font(.title3.weight(.semibold).monospacedDigit())
                                Spacer()
                                if !bpm.isEmpty {
                                    StatusBadge(text: "\(bpm) breaths/min", tint: .indigo)
                                }
                            }
                            Text("\(item.field("started_at"))  –  \(item.field("ended_at"))")
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)
                            if !notes.isEmpty {
                                Text(notes)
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

struct MealsView: View {
    @Bindable var store: AppStore

    var body: some View {
        let totals = store.data["today_nutrition"]
        let kcal = totals.number("calories_kcal")
        let protein = totals.field("protein_g")
        let carbs = totals.field("carbs_g")
        let fat = totals.field("fat_g")
        let meals = store.data.rows("meals")
        let cardPad: CGFloat = store.compactDensity ? 12 : 16

        VStack(alignment: .leading, spacing: store.compactDensity ? 10 : 16) {
            GlassPanel(cornerRadius: 20, padding: cardPad) {
                HStack(spacing: 16) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Today")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            Text("\(kcal)")
                                .font(.system(size: 30, weight: .semibold, design: .rounded).monospacedDigit())
                            Text("kcal")
                                .font(.headline)
                                .foregroundStyle(.secondary)
                        }
                    }

                    Spacer()

                    HStack(spacing: 10) {
                        MacroPill(label: "Protein", value: protein.isEmpty ? "0" : protein, tint: .blue)
                        MacroPill(label: "Carbs", value: carbs.isEmpty ? "0" : carbs, tint: .orange)
                        MacroPill(label: "Fat", value: fat.isEmpty ? "0" : fat, tint: .purple)
                    }
                }
            }

            SectionHeader("Recent meals", count: meals.count, symbol: "fork.knife")
            if meals.isEmpty {
                EmptyStateRow(symbol: "fork.knife", message: "No meals recorded yet.")
            } else {
                ForEach(Array(meals.enumerated()), id: \.offset) { _, item in
                    let energy = item.field("calories_kcal")
                    let summary = item.field("summary")
                    let note = item.field("note")
                    let error = item.field("error")
                    SurfaceCard(cornerRadius: 16, padding: cardPad) {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 8) {
                                Text(item.field("eaten_at"))
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(.secondary)
                                StatusBadge(text: item.field("status"), tint: .secondary)
                                Spacer()
                                if !energy.isEmpty {
                                    Text("\(energy) kcal")
                                        .font(.headline.monospacedDigit())
                                }
                            }
                            if !summary.isEmpty {
                                Text(summary)
                                    .font(.body)
                            }
                            if !note.isEmpty {
                                Text(note)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                            if !error.isEmpty {
                                Text(error)
                                    .font(.caption)
                                    .foregroundStyle(.red)
                            }
                        }
                    }
                }
            }
        }
    }
}

private struct MacroPill: View {
    let label: String
    let value: String
    let tint: Color

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.caption2.weight(.semibold))
                .foregroundStyle(.secondary)
            Text("\(value) g")
                .font(.subheadline.weight(.semibold).monospacedDigit())
                .foregroundStyle(tint)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(tint.opacity(0.12))
        )
    }
}
