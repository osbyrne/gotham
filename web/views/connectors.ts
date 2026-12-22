import * as stylex from "@stylexjs/stylex";
import type { Html } from "effect/ui/html";
import { Message, asConnectors, type Model } from "../model";
import { styles } from "../styles";
import { formatTime, type ConnectorProvider } from "../types";
import { icon, statusPillStyle } from "../ui";

function renderProviderCell(
  h: Html.H<Message>,
  model: Model,
  p: ConnectorProvider,
) {
  const isEditing = model.expandedProvider === p.provider;
  const copied = model.copiedRedirectProvider === p.provider;

  return h.article.class(stylex.props(styles.panel).className).children(
    h.div.class(stylex.props(styles.panelHeader).className).children(
      h.div.class(stylex.props(styles.row).className).children(
        icon(h, "plug", 13),
        h.h3.class(stylex.props(styles.panelTitle).className).children(p.name),
        h.span.class(stylex.props(styles.pill, statusPillStyle(p.status)).className).children(p.status),
      ),
      h.span.class(stylex.props(styles.faint).className).children(`${p.event_count} events`),
    ),

    h.div.class(stylex.props(styles.panePad).className).children(
      h.span.class(stylex.props(styles.muted).className).children(p.subtitle),

      h.div.class(stylex.props(styles.row).className).children(
        ...p.capabilities.map((cap) => h.span.class(stylex.props(styles.pill).className).children(cap)),
      ),

      p.connected
        ? h.span.class(stylex.props(styles.faint).className).children(
            `Account: ${p.account_label || "Connected"}${p.sync_state ? ` · Last sync ${formatTime(p.sync_state.last_synced_at)} (${p.sync_state.last_count})` : ""}`,
          )
        : h.span.class(stylex.props(styles.faint).className).children(
            p.configured
              ? `Configured${p.credentials_from_env ? " (from environment)" : ""} · Ready to authorize`
              : `Missing ${p.env_client_id}${p.requires_client_secret ? " and secret" : ""}`,
          ),

      p.last_error
        ? h.div.class(stylex.props(styles.banner, styles.bannerError).className).children(p.last_error)
        : null,

      h.div.class(stylex.props(styles.row).className).children(
        p.connected
          ? h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
              .on("click", Message.SyncProvider({ provider: p.provider }))
              .children(icon(h, "refresh-cw", 12), "Sync now")
          : !p.configured
            ? null
            : h.button
                .attr("type", "button")
                .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                .on("click", Message.StartOAuth({ provider: p.provider }))
                .children(icon(h, "external-link", 12), p.provider === "google" ? "Connect Google" : "Connect OAuth"),
        p.connected
          ? h.button
              .attr("type", "button")
              .class(stylex.props(styles.btn, styles.btnDanger, styles.btnSmall).className)
              .on("click", Message.DisconnectProvider({ provider: p.provider }))
              .children("Disconnect")
          : null,
        h.button
          .attr("type", "button")
          .class(stylex.props(styles.btn, styles.btnSmall).className)
          .on(
            "click",
            Message.ToggleConfigureProvider({
              provider: p.provider,
              currentClientId: p.client_id,
            }),
          )
          .children(icon(h, "sliders", 12), isEditing ? "Close" : p.configured || p.connected ? "Configure" : `Set up ${p.name}`),
      ),
    ),

    isEditing
      ? h.div.class(stylex.props(styles.flushList).className).children(
          h.div.class(stylex.props(styles.inlineForm).className).children(
            h.div.class(stylex.props(styles.between).className).children(
              h.span.class(stylex.props(styles.faint).className).children(
                p.provider === "google"
                  ? "Create a Desktop app OAuth client in Google Cloud. Enter its client ID and secret below. The local callback is automatic."
                  : "Register this redirect URI in the provider console",
              ),
              h.a
                .class(stylex.props(styles.linkText).className)
                .attrs({ href: p.docs_url, target: "_blank", rel: "noreferrer" })
                .children("Console ↗"),
            ),
            h.div.class(stylex.props(styles.between).className).children(
              h.code.class(stylex.props(styles.codeBlock).className).style({ flex: "1" }).children(p.redirect_uri),
              h.button
                .attr("type", "button")
                .class(stylex.props(styles.btn, styles.btnSmall).className)
                .on(
                  "click",
                  Message.CopyRedirectUri({ provider: p.provider, uri: p.redirect_uri }),
                )
                .children(icon(h, "copy", 12), copied ? "Copied" : "Copy"),
            ),
            p.scopes
              ? h.span.class(stylex.props(styles.faint).className).children(`Scopes: ${p.scopes}`)
              : null,
          ),

          h.form
            .class(stylex.props(styles.inlineForm).className)
            .on("submit", Message.SaveOAuthConfig({ provider: p.provider }))
            .children(
              h.span.class(stylex.props(styles.panelTitle).className).children("OAuth2 App Credentials"),
              h.label.class(stylex.props(styles.fieldLabel).className).children(
                `Client ID (or ${p.env_client_id})`,
                h.input
                  .class(stylex.props(styles.input).className)
                  .attrs({ type: "text", required: "true", placeholder: "Paste OAuth Client ID" })
                  .value(model.oauthClientIdDraft)
                  .on("input", ({ value }) => Message.UpdateOAuthClientId({ value })),
              ),
              h.label.class(stylex.props(styles.fieldLabel).className).children(
                `Client Secret${p.has_client_secret ? " (saved; leave blank to keep)" : ""}`,
                h.input
                  .class(stylex.props(styles.input).className)
                  .attrs({
                    type: "password",
                    placeholder: p.has_client_secret ? "••••••••••••" : "Paste OAuth Client Secret",
                  })
                  .value(model.oauthClientSecretDraft)
                  .on("input", ({ value }) => Message.UpdateOAuthClientSecret({ value })),
              ),
              h.div.class(stylex.props(styles.row).className).children(
                h.button
                  .attr("type", "submit")
                  .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                  .children("Save credentials"),
              ),
            ),

          p.supports_manual_token
            ? h.form
                .class(stylex.props(styles.inlineForm).className)
                .on("submit", Message.SaveManualToken({ provider: p.provider }))
                .children(
                  h.span.class(stylex.props(styles.panelTitle).className).children("Direct Personal Access Token"),
                  h.div.class(stylex.props(styles.row).className).children(
                    h.label.class(stylex.props(styles.fieldLabel).className).children(
                      "Access token",
                      h.input
                        .class(stylex.props(styles.input).className)
                        .attrs({ type: "password", required: "true", placeholder: "Paste API / PAT token" })
                        .value(model.manualTokenDraft)
                        .on("input", ({ value }) => Message.UpdateManualToken({ value })),
                    ),
                    h.label.class(stylex.props(styles.fieldLabel).className).children(
                      "Account label",
                      h.input
                        .class(stylex.props(styles.input).className)
                        .attrs({ type: "text", placeholder: "e.g. Work workspace" })
                        .value(model.manualLabelDraft)
                        .on("input", ({ value }) => Message.UpdateManualLabel({ value })),
                    ),
                  ),
                  h.div.class(stylex.props(styles.row).className).children(
                    h.button
                      .attr("type", "submit")
                      .class(stylex.props(styles.btn, styles.btnSmall).className)
                      .children(icon(h, "key", 12), "Save token"),
                  ),
                )
            : null,
        )
      : null,
  );
}

export function renderConnectorsView(h: Html.H<Message>, model: Model) {
  const connectors = asConnectors(model);
  if (!connectors) {
    return h.div.class(stylex.props(styles.emptyState).className).children("Loading connectors…");
  }

  const connectedCount = connectors.providers.filter((p) => p.connected).length;

  return h.div.class(stylex.props(styles.workbench).className).children(
    h.section.class(stylex.props(styles.panel).className).children(
      h.div.class(stylex.props(styles.panelHeader).className).children(
        h.div.class(stylex.props(styles.row).className).children(
          icon(h, "plug", 13),
          h.h2.class(stylex.props(styles.panelTitle).className).children(
            `OAuth Connectors (${connectedCount}/${connectors.providers.length} Connected)`,
          ),
          h.span.class(stylex.props(styles.faint).className).children(
            `Loopback 127.0.0.1:${connectors.oauth_port} · ~/.gotham/gotham.sqlite`,
          ),
        ),
        h.div.class(stylex.props(styles.row).className).children(
          connectedCount > 0
            ? h.button
                .attr("type", "button")
                .class(stylex.props(styles.btn, styles.btnPrimary, styles.btnSmall).className)
                .on("click", Message.SyncProvider({ provider: "all" }))
                .children(icon(h, "refresh-cw", 12), "Sync all OAuth")
            : null,
          h.button
            .attr("type", "button")
            .class(stylex.props(styles.btn, styles.btnSmall).className)
            .on("click", Message.SyncLocal())
            .children(icon(h, "database", 12), "Sync local sources"),
        ),
      ),
    ),

    // Edge-to-edge 2-column provider matrix separated by 1px hairlines
    h.div.class(stylex.props(styles.connectorGrid).className).children(
      ...connectors.providers.map((p) => renderProviderCell(h, model, p)),
      connectors.providers.length % 2 === 1
        ? h.div.class(stylex.props(styles.panel).className)
        : null,
    ),

    // Full-bleed Local Machine Sources table
    h.section.class(stylex.props(styles.panel, styles.panelGrow).className).children(
      h.div.class(stylex.props(styles.panelHeader).className).children(
        h.h3.class(stylex.props(styles.panelTitle).className).children(
          icon(h, "database", 13),
          "Local Machine Sources",
        ),
        h.span
          .class(stylex.props(styles.faint).className)
          .children("Tasks · Calendar · Chrome · Health · Activity · Git"),
      ),
      connectors.local_sync_state.length > 0
        ? h.div.class(stylex.props(styles.tableWrap).className).children(
            h.table.class(stylex.props(styles.table).className).children(
              h.thead.children(
                h.tr.children(
                  h.th.class(stylex.props(styles.th).className).children("Source"),
                  h.th.class(stylex.props(styles.th).className).children("Last Sync"),
                  h.th.class(stylex.props(styles.th).className).children("Ingested"),
                  h.th.class(stylex.props(styles.th).className).children("Status"),
                ),
              ),
              h.tbody.children(
                ...connectors.local_sync_state.map((row) =>
                  h.tr.children(
                    h.td.class(stylex.props(styles.td).className).children(row.source),
                    h.td.class(stylex.props(styles.td).className).children(formatTime(row.last_synced_at)),
                    h.td.class(stylex.props(styles.td).className).children(String(row.last_count)),
                    h.td
                      .class(stylex.props(styles.td).className)
                      .children(row.last_error ? `Error: ${row.last_error}` : "Ok"),
                  ),
                ),
              ),
            ),
          )
        : h.div
            .class(stylex.props(styles.emptyState).className)
            .children("No local sources synced yet. Trigger Sync local from the menu bar or above."),
    ),
  );
}
