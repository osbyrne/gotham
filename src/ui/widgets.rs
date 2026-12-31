//! Shared view helpers: section headers, status badges, empty states, and small formatters.

use rune::{Color, El, col, row, text};
use rune_kit::{Badge, Kit};

/// `YYYY-MM-DD` in UTC from Unix seconds (0 or out-of-range renders empty, like the Swift app).
pub fn fmt_ts(sec: i64) -> String {
    if sec <= 0 || sec > 9_223_372_036 {
        return String::new();
    }
    // Howard Hinnant's civil_from_days.
    let days = sec.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

/// `90` → `1h 30m`, `45` → `45m`.
pub fn fmt_duration(minutes: i64) -> String {
    if minutes < 60 {
        return format!("{minutes}m");
    }
    format!("{}h {}m", minutes / 60, minutes % 60)
}

/// A section title with its count.
pub fn section_header(title: &str, count: usize, k: &Kit) -> El {
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(title.to_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(
            Badge::new(count.to_string())
                .build(k)
                .key(format!("count-{title}")),
        )
}

/// A muted line for empty sections.
pub fn empty_state(message: &str, k: &Kit) -> El {
    row().w_full().child(
        text(message.to_owned())
            .font(k.ty.small)
            .color(k.c.text_faint)
            .wrap(),
    )
}

/// A tinted status pill.
pub fn status_badge(label: &str, tint: Color, k: &Kit) -> El {
    Badge::new(label.to_owned())
        .color(tint)
        .build(k)
        .key(format!("badge-{label}"))
}

/// Status tints shared by the inbox and plan cards.
pub enum Status {
    Proposed,
    Ok,
    Rejected,
    Neutral,
    Active,
}

impl Status {
    pub fn color(self, k: &Kit) -> Color {
        match self {
            Status::Proposed => k.c.warning.icon,
            Status::Ok => k.c.success.icon,
            Status::Rejected => k.c.danger.icon,
            Status::Neutral => k.c.icon_faint,
            Status::Active => k.c.bg_accent,
        }
    }
}

/// Vertical stack of cards with the app's section rhythm.
pub fn stack(children: impl IntoIterator<Item = El>) -> El {
    col().w_full().gap(10.0).children(children)
}
