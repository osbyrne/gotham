//! Settings: appearance, connectors, and software updates.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Card, ControlSize, Field, Kit, SegmentedControl, TextInput};
use serde_json::Value;

use super::state::App;
use super::widgets::{self, Status};

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

const THEMES: [&str; 3] = ["System", "Light", "Dark"];

fn appearance(s: &App, k: &Kit) -> El {
    Card::new()
        .title("Appearance", None)
        .child(
            col().w_full().gap(12.0).child(
                row()
                    .w_full()
                    .center_y()
                    .child(text("Theme").font(k.ty.ui).color(k.c.text_base))
                    .child(col().grow(1.0))
                    .child(
                        SegmentedControl::new(&THEMES, Some(s.appearance))
                            .fit()
                            .on_pick(|s: &mut App, i: usize, _| s.appearance = i)
                            .build(k)
                            .key("theme-picker"),
                    ),
            ),
        )
        .description("⌃B toggles the sidebar. ⌃, opens Settings. ⌘R refreshes the active view.")
        .build(k)
        .key("appearance-card")
}

fn provider_card(s: &App, item: &Value, k: &Kit) -> El {
    let provider = field(item, "provider");
    let connected = item["connected"].as_bool().unwrap_or(false);
    let configured = item["configured"].as_bool().unwrap_or(false);
    let supports_token = item["supports_manual_token"].as_bool().unwrap_or(false);
    let requires_secret = item["requires_client_secret"].as_bool().unwrap_or(false);
    let account = field(item, "account_label");
    let subtitle = field(item, "subtitle");
    let last_error = field(item, "last_error");
    let open = s.expanded_provider.as_deref() == Some(provider.as_str());

    let status = if connected {
        Status::Ok
    } else if configured {
        Status::Proposed
    } else {
        Status::Neutral
    };
    let mut actions = row().gap(8.0);
    if connected {
        actions = actions
            .child(
                Button::new("Sync")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press({
                        let p = provider.clone();
                        move |s: &mut App| s.connector_action(&p, "sync")
                    })
                    .build(k)
                    .key(format!("sync-{provider}")),
            )
            .child(
                Button::new("Disconnect")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press({
                        let p = provider.clone();
                        move |s: &mut App| s.connector_action(&p, "disconnect")
                    })
                    .build(k)
                    .key(format!("disconnect-{provider}")),
            );
    } else if configured {
        actions = actions
            .child(
                Button::new("Connect")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press({
                        let p = provider.clone();
                        move |s: &mut App| s.connector_action(&p, "start_auth")
                    })
                    .build(k)
                    .key(format!("connect-{provider}")),
            )
            .child(
                Button::new(if open { "Cancel" } else { "Setup" })
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press({
                        let p = provider.clone();
                        move |s: &mut App| s.toggle_provider_setup(&p)
                    })
                    .build(k)
                    .key(format!("setup-{provider}")),
            );
    } else {
        actions = actions.child(
            Button::new(if open { "Cancel" } else { "Connect" })
                .variant(ButtonVariant::Submit)
                .control_size(ControlSize::Small)
                .disabled(s.busy())
                .on_press({
                    let p = provider.clone();
                    move |s: &mut App| s.toggle_provider_setup(&p)
                })
                .build(k)
                .key(format!("setup-{provider}")),
        );
    }

    let mut card = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(field(item, "name"))
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base)
                    .label(field(item, "name")),
            )
            .child(widgets::status_badge(
                &field(item, "status"),
                status.color(k),
                k,
            ))
            .children(
                (!account.is_empty()).then(|| text(account).font(k.ty.small).color(k.c.text_faint)),
            )
            .child(col().grow(1.0))
            .child(
                text(format!("{} events", number(item, "event_count")))
                    .font(k.ty.small)
                    .color(k.c.text_faint),
            )
            .child(actions),
    );
    if !subtitle.is_empty() {
        card = card.child(text(subtitle).font(k.ty.small).color(k.c.text_muted).wrap());
    }
    if !last_error.is_empty() {
        card = card.child({
            let e = last_error.clone();
            text(e.clone())
                .font(k.ty.small)
                .color(k.c.danger.fg)
                .wrap()
                .label(e)
        });
    }
    if open {
        card = card.child(setup_form(s, &provider, supports_token, requires_secret, k));
    }
    Card::new()
        .child(card)
        .build(k)
        .key(format!("provider-{provider}"))
}

fn setup_form(s: &App, provider: &str, supports_token: bool, requires_secret: bool, k: &Kit) -> El {
    let item = s
        .connectors
        .as_ref()
        .and_then(|c| c["providers"].as_array())
        .and_then(|list| {
            list.iter()
                .find(|p| p["provider"].as_str() == Some(provider))
        })
        .cloned()
        .unwrap_or_default();
    let docs_url = field(&item, "docs_url");
    let redirect_uri = field(&item, "redirect_uri");
    let mut form = col().w_full().gap(10.0).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .children(supports_token.then(|| {
                SegmentedControl::new(
                    &["Access token", "OAuth app"][..],
                    Some(if s.auth_token { 0 } else { 1 }),
                )
                .fit()
                .on_pick(|s: &mut App, i: usize, _| s.auth_token = i == 0)
                .build(k)
                .key("auth-mode")
            }))
            .child(col().grow(1.0))
            .children((!docs_url.is_empty()).then(|| {
                Button::new("Developer settings ↗")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press({
                        let url = docs_url.to_owned();
                        move |s: &mut App| s.open_url(&url)
                    })
                    .build(k)
                    .key(format!("docs-{provider}"))
            })),
    );
    if supports_token && s.auth_token {
        form = form
            .child(
                Field::new()
                    .label("Token")
                    .control(
                        TextInput::new(&s.access_token)
                            .placeholder(format!("{provider} personal access token"))
                            .on_edit(|s: &mut App| &mut s.access_token)
                            .build(k)
                            .grow(1.0),
                    )
                    .build(k),
            )
            .child(
                Field::new()
                    .label("Account")
                    .control(
                        TextInput::new(&s.account_label)
                            .placeholder("Account label (optional)")
                            .on_edit(|s: &mut App| &mut s.account_label)
                            .build(k)
                            .grow(1.0),
                    )
                    .build(k),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(col().grow(1.0))
                    .child(
                        Button::new("Connect with token")
                            .variant(ButtonVariant::Submit)
                            .control_size(ControlSize::Small)
                            .disabled(s.busy())
                            .on_press({
                                let p = provider.to_owned();
                                move |s: &mut App| s.connect_with_token(&p)
                            })
                            .build(k)
                            .key(format!("connect-token-{provider}")),
                    ),
            );
    } else {
        if !redirect_uri.is_empty() {
            form = form.child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(text("Redirect URI:").font(k.ty.small).color(k.c.text_muted))
                    .child(
                        text(redirect_uri.to_owned())
                            .font(k.ty.small.mono())
                            .color(k.c.text_base),
                    ),
            );
        }
        form = form.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    Field::new()
                        .label("Client ID")
                        .control(
                            TextInput::new(&s.client_id)
                                .placeholder("OAuth Client ID")
                                .on_edit(|s: &mut App| &mut s.client_id)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Secret")
                        .control(
                            TextInput::new(&s.client_secret)
                                .placeholder(if requires_secret {
                                    "OAuth Client Secret"
                                } else {
                                    "Client Secret (optional)"
                                })
                                .on_edit(|s: &mut App| &mut s.client_secret)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Button::new("Save & Connect")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press({
                            let p = provider.to_owned();
                            move |s: &mut App| s.configure_connector(&p)
                        })
                        .build(k)
                        .key(format!("configure-{provider}")),
                ),
        );
    }
    let _ = item;
    form
}

fn connectors(s: &App, k: &Kit) -> El {
    let Some(data) = &s.connectors else {
        return widgets::empty_state(
            if s.busy() {
                "Loading connectors…"
            } else {
                "No connectors loaded"
            },
            k,
        );
    };
    let providers = data["providers"].as_array().cloned().unwrap_or_default();
    let local = data["local_sync_state"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut pane = col()
        .w_full()
        .gap(10.0)
        .child(widgets::section_header("Connectors", providers.len(), k))
        .children(if providers.is_empty() {
            vec![widgets::empty_state("No connectors available.", k)]
        } else {
            providers.iter().map(|p| provider_card(s, p, k)).collect()
        });
    if !local.is_empty() {
        pane = pane.child(widgets::section_header("Local sources", local.len(), k));
        for source in &local {
            pane = pane.child(
                Card::new()
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(field(source, "source"))
                                    .font(k.ty.ui)
                                    .color(k.c.text_base),
                            )
                            .child(col().grow(1.0))
                            .child(
                                text(widgets::fmt_ts(number(source, "last_synced_at")))
                                    .font(k.ty.small)
                                    .color(k.c.text_faint),
                            ),
                    )
                    .build(k)
                    .key(format!("source-{}", field(source, "source"))),
            );
        }
    }
    pane
}

fn updates(s: &App, k: &Kit) -> El {
    let status = s.updates.as_ref();
    let mut body = col().w_full().gap(10.0);
    match status {
        None => {
            body = body.child(widgets::empty_state(
                "Check GitHub for a newer Gotham release.",
                k,
            ))
        }
        Some(u) => {
            let current = field(u, "current");
            let available = field(u, "available");
            let managed = u["managed"].as_bool().unwrap_or(false);
            let message = if managed {
                format!("Nix App Store manages Gotham {current}.")
            } else if available.is_empty() {
                format!("Gotham {current} is up to date.")
            } else {
                format!("Gotham {available} is available. You have {current}.")
            };
            body = body.child(
                text(message.clone())
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .wrap()
                    .label(message)
                    .key("updates-status"),
            );
        }
    }
    body = body.child(
        row()
            .gap(8.0)
            .child(
                Button::new("Check for updates")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(|s: &mut App| s.check_updates())
                    .build(k)
                    .key("check-updates"),
            )
            .child(
                Button::new("Open Nix App Store")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(|s: &mut App| s.open_nix_updates())
                    .build(k)
                    .key("open-nix-store"),
            )
            .children(
                (!s.updates
                    .as_ref()
                    .is_none_or(|u| field(u, "available").is_empty()))
                .then(|| {
                    Button::new("Install and restart")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| {
                            let version = s
                                .updates
                                .as_ref()
                                .map(|u| field(u, "available"))
                                .unwrap_or_default();
                            s.install_update(&version);
                        })
                        .build(k)
                        .key("install-update")
                }),
            ),
    );
    Card::new()
        .title("Software updates", None)
        .child(body)
        .build(k)
        .key("updates-card")
}

/// Menu bar and foreground capture controls.
fn services_card(s: &App, k: &Kit) -> El {
    let login_label = match s.login_enabled {
        Some(true) => "Enabled".to_owned(),
        Some(false) => "Disabled".to_owned(),
        None => "Unknown".to_owned(),
    };
    let card = col().w_full().gap(12.0)
        .child(
            row().w_full().center_y()
                .child(
                    col().gap(2.0)
                        .child(text("Open at login").font(k.ty.ui).color(k.c.text_base))
                        .child(text(login_label).font(k.ty.small).color(k.c.text_muted)),
                )
                .child(col().grow(1.0))
                .child(
                    Button::new(if s.login_enabled.unwrap_or(false) { "Disable" } else { "Enable" })
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut App| s.toggle_login_item())
                        .build(k)
                        .key("toggle-login"),
                ),
        )
        .child(
            row().w_full().center_y()
                .child(
                    col().gap(2.0)
                        .child(text("Foreground activity").font(k.ty.ui).color(k.c.text_base))
                        .child(
                            text(if s.capture_failed {
                                "Recorder error".to_owned()
                            } else if s.capture_on {
                                "Recording".to_owned()
                            } else {
                                "Paused".to_owned()
                            })
                            .font(k.ty.small)
                            .color(if s.capture_failed { k.c.danger.fg } else { k.c.text_muted }),
                        ),
                )
                .child(col().grow(1.0))
                .child(widgets::status_badge(
                    if s.capture_failed { "Error" } else if s.capture_on { "Recording" } else { "Paused" },
                    if s.capture_failed {
                        Status::Rejected.color(k)
                    } else if s.capture_on {
                        Status::Ok.color(k)
                    } else {
                        Status::Neutral.color(k)
                    },
                    k,
                ))
                .child(
                    Button::new(if s.capture_on { "Pause capture" } else { "Start capture" })
                        .variant(if s.capture_on { ButtonVariant::Neutral } else { ButtonVariant::Submit })
                        .control_size(ControlSize::Small)
                        .disabled(s.activity.is_none())
                        .on_press(|s: &mut App| s.toggle_capture())
                        .build(k)
                        .key("toggle-capture"),
                ),
        )
        .child(
            row().w_full().gap(8.0).center_y()
                .child(
                    Button::new(if s.titles_on { "Window titles: On" } else { "Window titles: Off" })
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .disabled(s.activity.is_none())
                        .on_press(|s: &mut App| s.toggle_titles())
                        .build(k)
                        .key("toggle-titles"),
                )
                .children((s.activity.is_some() && !s.titles_trusted).then(|| {
                    Button::new("Accessibility settings")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut App| s.open_accessibility_settings())
                        .build(k)
                        .key("open-accessibility")
                }))
                .child(col().grow(1.0))
                .child(
                    Button::new(if s.pending_clear { "Confirm clear" } else { "Clear activity history" })
                        .variant(if s.pending_clear { ButtonVariant::Danger } else { ButtonVariant::Neutral })
                        .control_size(ControlSize::Small)
                        .disabled(s.activity.is_none())
                        .on_press(|s: &mut App| s.clear_activity())
                        .build(k)
                        .key("clear-activity"),
                ),
        )
        .child(
            text("The Chrome extension bridge (127.0.0.1:4782) and the Android LAN endpoint (port 4784) run while Gotham is open.")
                .font(k.ty.small)
                .color(k.c.text_faint)
                .wrap(),
        );
    Card::new()
        .title("Menu bar & activity capture", None)
        .child(card)
        .build(k)
        .key("services-card")
}

pub fn body(s: &App, k: &Kit) -> El {
    col()
        .key("settings")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(appearance(s, k))
        .child(connectors(s, k))
        .child(services_card(s, k))
        .child(updates(s, k))
}
