//! App shell: an OpenCode-style sidebar of workspace views beside a detail pane in a SplitView.

use rune::{App as RuneApp, AppSpec, Chrome, Cx, El, Key, KeyEvent, Tx};
use rune_kit::shell::{self, Sidebar, SidebarRow, SidebarToggle, SplitView, Toolbar};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons;

use super::panes;
use super::state::{App, Tab};
fn icon_for(tab: Tab) -> &'static rune::Icon {
    match tab {
        Tab::Inbox => &icons::PROMPT,
        Tab::Plan => &icons::CHECKLIST,
        Tab::Events => &icons::DOT_GRID,
        Tab::Sql => &icons::CODE,
        Tab::Ontology => &icons::CUBE,
        Tab::Dossier => &icons::FILE_DOCUMENT,
        Tab::Calendar => &icons::GRID_PLUS,
        Tab::Health => &icons::WAVEFORM,
        Tab::Settings => &icons::SETTINGS_GEAR,
    }
}

fn sidebar(s: &App, k: &Kit) -> El {
    let mut sb = Sidebar::new().label("Workspace").row_gap(4.0);
    for tab in Tab::ALL {
        sb = sb.child(
            SidebarRow::new(tab.title())
                .icon(icon_for(tab))
                .height(32.0)
                .selected(s.tab == tab)
                .on_select(move |s: &mut App, _| s.tab = tab)
                .build(k)
                .key(format!("tab-{tab:?}")),
        );
    }
    sb.footer(
        SidebarRow::new("Settings")
            .icon(&icons::SETTINGS_GEAR)
            .height(32.0)
            .selected(s.tab == Tab::Settings)
            .on_select(|s: &mut App, _| s.tab = Tab::Settings)
            .build(k)
            .key("tab-settings"),
    )
    .build(k)
}

/// The whole window: sidebar + detail pane + toolbar.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    let dark = match s.appearance {
        1 => false,
        2 => true,
        _ => cx.system_dark(),
    };
    let k = rune_theme_opencode::kit(dark);
    let toolbar = Toolbar::new().title(s.tab.title()).trailing(
        IconButton::new(&icons::REFRESH)
            .variant(IconButtonVariant::GhostMuted)
            .label("Refresh")
            .help("Refresh (⌘R)")
            .on_press(|s: &mut App| s.refresh())
            .build(k)
            .key("refresh"),
    );
    SplitView::new(panes::body(s, k))
        .sidebar(&s.sidebar, |s: &mut App| &mut s.sidebar, sidebar(s, k))
        .toolbar(toolbar)
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        .sidebar_padding(14.0, 8.0)
        .sidebar_toggle(
            SidebarToggle::new()
                .size(ControlSize::Large)
                .past_lights(16.0)
                .edge(18.0)
                .gap(4.0)
                .in_header(),
        )
        .build(k)
}

fn setup(s: &mut App, waker: rune::Waker) {
    s.attach_waker(waker);
}

fn poll(s: &mut App, _now: f64, tx: &mut Tx) -> bool {
    let mut changed = s.poll(tx);
    changed |= super::state::poll_services(s, tx);
    if s.restart {
        super::macos::tray_shutdown();
        tx.quit();
    }
    changed
}

/// App-level keyboard handling, shared by the real loop and the headless tests.
pub(crate) fn on_key(s: &mut App, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if shell::is_sidebar_toggle(ev) {
        s.sidebar.toggle();
        return true;
    }
    // ⌘, (the system settings chord) and the requested ⌃, both open Settings.
    if ev.is_command(',') || (ev.key == Key::Text(",".to_owned()) && ev.mods.ctrl) {
        s.tab = Tab::Settings;
        return true;
    }
    if ev.is_command('r') {
        s.refresh();
        return true;
    }
    false
}

/// Enters the Rune event loop; returns only when the app quits.
pub fn launch(ws: gotham::Workspace, services: bool, capture: bool) -> anyhow::Result<()> {
    let spec = AppSpec {
        scenes: &[],
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Gotham", (1120.0, 720.0), App::headless, view)
    };
    RuneApp::new(spec)
        .init(move || App::with_workspace(ws, services, capture))
        .chrome(Chrome {
            full_size_content: true,
            traffic_lights: Some((16.0, 25.0)),
            drag_regions: true,
        })
        // Closing the window hides Gotham while it keeps running in the menu bar.
        .on_close_request(|_s: &mut App, tx: &mut rune::Tx| {
            tx.hide_app();
            rune::CloseResponse::Defer
        })
        .keep_running()
        .run();
    Ok(())
}
