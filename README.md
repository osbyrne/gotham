# Gotham

[Native Blood app and build instructions](blood/README.md)

Gotham helps me choose what deserves my attention and keep several projects moving in parallel. Its first screen answers “What’s the next decision to make or thing to do?”

## Fast iteration on macOS

Run `bun run iterate` after installing dependencies. This starts the desktop app and opens [the live website](http://127.0.0.1:1420) with the development extension in a separate Chrome for Testing profile. It uses Node 22.17 or newer and looks for Playwright’s cached Chrome for Testing binary. Set `GOTHAM_CHROME` to override the executable path.

Vite updates both interfaces, WXT reloads the extension, and Rust changes rebuild and restart the affected processes. Quit the packaged app first so the development app can own the recorder. Press Ctrl+C to stop the session. Packaging changes such as Control Center still need `bun run desktop`.

## Local prototype

Install dependencies with `bun install --frozen-lockfile`. On macOS, run `bun run dev` for the Tauri desktop app with Vite live reload. Run `bun run desktop` to package `target/release/bundle/macos/Gotham.app`. Both Rust packages share the workspace lockfile and target directory. The desktop app calls the Rust library through Tauri commands. The shared navigation and toolbar use Effect UI and StyleX. The existing page views still use JavaScript and CSS.

For browser access, run `bun run start` and open [Gotham](http://127.0.0.1:4781). This builds the frontend into `dist` and starts Axum. Rebuild with `bun run build` after frontend edits and refresh the browser. Use `GOTHAM_PORT` to change the browser server port or `GOTHAM_DATA` to choose another data directory in either mode.

The Rust server binds to IPv4 loopback only. Tasks, answers, project outcomes and ratings live in `~/.gotham/gotham.sqlite` by default. Keep that folder private. It is an ordinary SQLite database. This prototype has no login or remote access and should stay on loopback. Opening the Mac app at login is optional.

- **Today** starts with four editable suggestions. Set your available time to reorder the queue. An active focus stays first. Due and priority work outrank time fit. Within a tier, personal inputs precede starter suggestions, stalled projects get a boost, and less recently completed projects win ties. Focus time shows the current session. Tomorrow hides a task until the next local day.
- **Inbox** surfaces pending Tier 2 agent proposals for one-click approval or rejection, recent automated decisions with one-click undo, bucket sync and brief generation, open commitments, and full-text search across every synced source.
- **Tasks** lets you add, search, complete and restore work. Select “This needs a decision” to record an answer and its reasoning at completion. Search those answers under Decisions. The Google Tasks importer accepts JSON with an `items` array of tasks or lists containing tasks, or a top-level array. It copies open tasks into one selected project with a 30-minute estimate. Existing IDs are skipped. There is no live Google connection or write-back.
- **Calendar** maps out daily and weekly activity on a color-coded 24-hour timeline, combining Gotham focus sessions, Chrome extension samples, Mac desktop capture (when enabled) and manual logs. Any unaccounted elapsed time is marked Unknown and can be logged in one click, and sleep intervals can be logged manually or imported from JSON.
- **Projects** lets you pause work and record an outcome for the current Monday–Sunday week. Advanced and reached outcomes require evidence. A task completion alone does not count as a verified outcome.
- **Library** reads local Git branches from checkouts up to four levels below `~/code`, plus local Codex, T3 Code, OpenCode and Claude Code metadata. It reads session titles or filenames and paths, with no transcript analysis. Sources can overlap. Database layouts are version-dependent. Load GitHub reads repository metadata using your signed-in `gh` CLI. Results stay in the page until you create a task from one.
- **Review** tracks recorded interactions and feedback separately from project progress. Ratings are editable per task per local day. The same issue reported on two days in a week suggests a change. The prototype uses explicit rules, with no external model calls, notifications or automatic changes to those rules.

Packaging the Mac app requires Xcode 26 or newer. On macOS 26 or newer, open the packaged app once, then use Edit Controls in Control Center to add Gotham. The control uses the system hourglass symbol. The menu bar uses a monochrome outline that adapts to its background.

Edit [the eye icon source](assets/icon-source.png) or [the menu bar SVG](assets/menu.svg) and run `sh scripts/icons.sh` to regenerate the app, menu bar, website tab and browser extension icons. Rebuild the desktop and extension packages after regenerating them.

Run `bun run check`, `cargo test --workspace --locked` and `cargo clippy --workspace --locked --all-targets -- -D warnings`. For an isolated trial, use `GOTHAM_DATA=$(mktemp -d) bun run dev`. The app uses Arial and bundles a subset of [Lucide](web/public/lucide-LICENSE) locally.

## Personal intelligence (Bucket, Ontology, MCP, Decisions)

Gotham consolidates data across sources into a single SQLite bucket (`~/.gotham/gotham.sqlite`) with full-text search (FTS5), an ontology graph, local analysis briefs, a CLI, a local MCP stdio server, and a tiered decision engine.

### Unified bucket and connectors
- `event` and `event_fts` store append-only or idempotent (`(source, external_id)`) records from tasks, calendar entries, Chrome hourly summaries, health (sleep and meals), Mac activity (`activity.sqlite`), local Git repos, coding agent sessions (T3 Code, Codex, OpenCode, Claude Code), optional GitHub repos, and arbitrary JSONL streams.
- Automatic 30-day pruning is disabled so long-horizon analysis works; manual clear commands still erase history when requested.

### Ontology layer
- `entity`, `entity_edge`, `event_entity`, and `commitment` connect people, projects, tools, organizations, places, accounts, and promises to underlying events.
- Running sync also bootstraps entities and event links deterministically from your bucket (pass `--no-ontology` to skip).

### CLI and local MCP server
Run subcommands directly through the `gotham` binary (running with no arguments or `serve` starts the local Axum HTTP server as before):

```sh
cargo run --locked -- sync                 # sync all local sources + bootstrap ontology
cargo run --locked -- sync github          # opt-in GitHub repo sync via gh CLI
cargo run --locked -- stats                # bucket counts and sync state
cargo run --locked -- search "payment"     # FTS5 search across all sources
cargo run --locked -- timeline --days 7    # chronological event feed
cargo run --locked -- sql "SELECT source, count(*) FROM event GROUP BY source"
cargo run --locked -- brief --days 7 --save
cargo run --locked -- ingest --jsonl < events.jsonl
cargo run --locked -- entity list
cargo run --locked -- commitment list
cargo run --locked -- decision list
cargo run --locked -- mcp                  # start JSON-RPC 2.0 MCP server on stdio
```

`gotham mcp` exposes 17 tools over stdio (`gotham_bucket_stats`, `gotham_search_events`, `gotham_timeline`, `gotham_ingest_event`, `gotham_sync`, `gotham_query_sql`, `gotham_list_entities`, `gotham_get_entity`, `gotham_upsert_entity`, `gotham_link_entities`, `gotham_list_commitments`, `gotham_record_commitment`, `gotham_generate_brief`, `gotham_propose_decision`, `gotham_list_decisions`, `gotham_resolve_decision`, `gotham_decision_stats`). `gotham_query_sql` executes strictly against a read-only SQLite connection (`SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON`).

### Tiered decision and action engine
Every AI-proposed or automated action is recorded in `decision_action` with rationale, evidence event IDs, policy version, audit trail, and enforced minimum autonomy tiers:
- **Tier 0 (auto internal):** `upsert_entity`, `link_entities`, `link_event_entity`, `record_commitment`, `ingest_event`.
- **Tier 1 (auto, logged, reversible via undo):** `create_task`, `defer_task`, `complete_task`, `resolve_commitment`, `log_calendar`.
- **Tier 2 (proposal requiring explicit approval):** `delete_task`, `external_action`, or any action explicitly escalated to Tier 2. Callers can never downgrade a Tier 2 action to Tier 0 or 1.

## Chrome extension

Run `bun run extension` to build with WXT after installing dependencies. At `chrome://extensions`, enable Developer mode, choose Load unpacked and select `browser-dist`. Reload the extension there after rebuilding.

Use `bun run extension:dev` for WXT live reload in a development browser. Run `bun run extension:zip` to build a versioned Chrome archive in `.output`.

Start Gotham locally (either the Mac app on port `4782` or the web server on port `4781`) and click the extension icon. The extension detects the running local app automatically. If neither is running, it shows **Disconnected** and asks you to run the app.

The first time a browser connects, Gotham opens a `localhost` pairing window and asks you to create or verify a Passkey (such as Touch ID). Once verified, the extension stores the workspace token in local Chrome storage and connects automatically on future opens. To revoke access, stop Gotham for that workspace, remove `~/.gotham/browser.key`, and restart (or click **Disconnect** in the extension header).

The popup shows the next action and its reason. Review the editable page title, link, notes, project and estimate before saving. Links omit credentials, query and fragment. Paths and titles can still be sensitive. Refresh Gotham to see new tasks. Switching workspaces does not copy data. Offline saves require a retry.

Site activity starts off. Start sampling requests tab and idle access. Once per minute it checks the focused normal window while the computer is active and sends only the active web hostname. Incognito, IP addresses, local single-label names, .local, localhost and excluded domains and subdomains are skipped. Hostnames may still reveal private information. Missed samples are dropped. Today shows the five most sampled sites using the destination's clock. These counts are approximate and do not establish progress.

Stop sampling and Clear site history in the extension to erase samples for the whole connected workspace. Mac capture controls are independent. Changing destinations turns sampling off. Gotham stores at most one sample per minute in gotham.sqlite and retains samples and synced hourly summaries until you clear site history. Saved tasks remain until deleted separately.

Run `bun test web extension` for frontend tests.

## Background activity on macOS

Open Activity in the Mac app and choose Start capture. Closing the window leaves Gotham running. The menu bar shows capture status and offers Open Gotham, Pause capture or Start capture, and Quit Gotham. Pause persists across launches. Quit stops the process but keeps the capture preference. Open at login uses the packaged app on macOS 13 or later. To disable it, turn it off in Activity or in System Settings → General → Login Items.

To start a fresh packaged instance quietly with capture enabled, run `open -g ~/Applications/Gotham.app --args --background --capture` if installed there. Launch arguments only apply at process startup. One desktop process owns each workspace. To develop alongside the installed app, run `GOTHAM_DATA=$(mktemp -d) bun run dev`.

The recorder checks the foreground app every five seconds and on workspace changes. It stores app names and bundle identifiers, sleep and wake markers, locked or display-off intervals, and idle time after two minutes without input. Active time estimates foreground use. Reading without input can look idle. Gaps over 15 seconds split intervals. A day uses the Mac’s current local time zone. Multiple quick switches can be missed. Passwords, Keychain Access and selected third-party password managers are marked excluded. Those exclusions do not cover sensitive content in other apps.

Window titles are off by default and require Accessibility permission. They can reveal private browsing or document names. Disabling titles stops future collection. Clear history deletes all recorded intervals, including titles, and leaves capture settings unchanged. Pause first to keep the history empty.

The desktop recorder uses a separate owner-only SQLite file at `~/.gotham/activity.sqlite` or inside `GOTHAM_DATA`. It is unencrypted and may be included in system backups. Gotham keeps intervals until you clear activity history. Clearing also removes any copies synced to gotham.sqlite. The browser server does not expose this database. No screenshots, typed text, clipboard contents or remote uploads are part of this recorder.

Run `bun test web` for the daily time calculations in addition to the checks above.

## Android app (NitroUI)

The Android app lives in `mobile/` and is built with NitroUI (`0.6.1`) and local Kotlin Nitro modules under `mobile/Modules/GothamNative/`.

Use JDK 17, Python 3, Bun and the Android SDK command-line tools. Set `ANDROID_HOME` to your SDK directory. On Apple Silicon with Homebrew, run the following from the repository root.

```sh
cd mobile
export ANDROID_HOME=/opt/homebrew/share/android-commandlinetools
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmake/3.22.1/bin:$PATH"
bun run android:setup
bun install --frozen-lockfile
bun run android
```

The setup command installs the packages in `android/sdk-packages.txt`, including CMake with Ninja. Use a connected device or an existing emulator. For a build without a device, run `bun run android --build-only`.

After the build finishes, run `bun run android:clean` from `mobile/` to remove local Gradle and NitroUI build output, including APKs. The next build recompiles native code. Shared SDK packages and Gradle caches stay installed.

- **Pair with Gotham**: Gotham keeps its web UI on `127.0.0.1` and opens a mobile-only endpoint on LAN port `4784` (configurable via `GOTHAM_MOBILE_PORT` and `GOTHAM_MOBILE_HOST`, or `GOTHAM_MOBILE_PORT=0` to disable), authenticated with `~/.gotham/mobile.key` (or `$GOTHAM_DATA/mobile.key`). Open **Health** in Gotham web or desktop and tap **Scan QR Code to Pair** in the Android app's **Server** tab over the same Wi-Fi network. On the Android emulator you can also point manually to `http://10.0.2.2:4781`.
- **Sleep and opt-in breathing listening**: Passive sleep schedule estimation uses overnight screen-off transitions without opening the microphone. Breathing pattern listening is off by default; it only starts a `microphone` foreground service with a persistent notification and one-tap **Stop listening** control when you start a breathing session or arm a bedtime window, processes audio strictly in memory on-device, and can auto-stop when the phone unlocks.
- **Meal photos and nutrition estimation**: Captured or picked meal photos are scaled on-device, queued offline if the server is unreachable, and uploaded to `/mobile/meals` with the confirmed eating time and optional note. Configure vision analysis on the server with `GEMINI_API_KEY`, `OPENAI_API_KEY` (and optional `GOTHAM_VISION_URL`), or `OLLAMA_HOST` / `GOTHAM_OLLAMA_URL` (override with `GOTHAM_VISION_PROVIDER` and `GOTHAM_VISION_MODEL`, or set `GOTHAM_VISION_PROVIDER=none` to keep meals `pending`).

## Product direction

The sections below describe the intended manager, including capabilities beyond the local prototype.

## What the manager does

- As an executive assistant, remember promises, prepare the materials for the next action and follow up when something changes.
- As chief of staff, choose the next action across projects, explain the tradeoff and call out work that can wait.
- As a coach, ask about repeated friction, review what actually helped and suggest one change to try.

These roles share one conversation, one plan and one notification budget. I can correct a fact, decline a recommendation, pause a project or ask why something came up.

## A day with Gotham

At the weekly review, agree on one observable outcome for each active project, including what counts as progress. Allow projects to move at different speeds. Seeing activity in several repositories does not establish progress toward an outcome.

When I’m ready for work, check commitments with real deadlines first. Then look for actions that unblock someone else, fit the available time or protect a project at risk of missing its agreed outcome. Preserve the current focus unless something material changes. Show a single recommendation, its reason, the relevant sources and what can wait.

Ask a question only if the answer could change the plan. For example, “You marked the callback for today. Did you promise a specific time?” If I’m unavailable, keep the uncertainty visible. Silence does not cancel a promise. If I defer a task, record when or under what conditions to reconsider it.

Offer a quick way to start, delegate, defer or correct the recommendation. Prepare agent work with the relevant constraints and evidence. Keep externally visible actions and new permissions under my control.

At the end of the day, reconcile new evidence before asking for updates. At the end of the week, show progress, gaps, surprises and one proposed adjustment. Let me ask for the full history without requiring me to read it every day.

## Bring the context together

Discover all available lists, repositories, worktrees, project folders and agent conversations within connected sources. Preserve incomplete imports, source links, last successful sync time and deletions. Match records by source identity and link related work across tools. A project can span several repos or none. A new repo alone doesn't create a new obligation.

Start with Google Tasks, GitHub, local Git, Codex, T3 Code, Claude Code and OpenCode. Add calendar, notes, files, contacts, correspondence and call outcomes as permissions allow. Distinguish my commitments, suggestions, agent reports and verified results. When a decision changes, preserve what replaced it and why.

Later, support sleep, meals, training frequency, weight and height. Let me choose which signals inform planning and where they can be stored. Ask how much capacity I have today before drawing conclusions from a measurement. Keep personal goals separate from work output.

## What stays awake

- **water** runs the desktop app and local indexing. Keep the current plan usable offline and queue changes for the next sync.
- **air** is the proposed always-on Linux host, reached over SSH through Rayfish. Run scheduled reviews, long-running agents, shared memory and a single notification queue here. Only synced or independently reachable sources can update while water sleeps.
- **Phone** shows the next action, accepts quick answers and captures new thoughts. Cache the latest plan and queue answers offline. Show a discreet notification by default, with the details inside Gotham.

Each interaction has a stable identity across devices. If a commitment changes on the phone, invalidate any pending reminder about the old version. Suppress expired notifications after reconnecting. If air is unavailable, show the last sync time and continue locally. Never assume a sleeping machine completed a task.

Collect broadly within each connected source, with separate controls for local indexing, server replication and model access. Start with source references and necessary excerpts. Keep secrets, sensitive transcripts and raw health records out of notifications. Support exclusion and deletion throughout derived memory.

## How Gotham learns

The central question is whether choosing work gets easier while active projects keep moving. A fast choice that neglects a project is a reason to investigate. The [metrics schema](src/metrics.sql) tracks three kinds of evidence.

| Question | Measure | Interpretation |
| --- | --- | --- |
| Is choosing easier? | Mean reported seconds to choose and number of timed choices | Optional samples. Missing times stay unknown. |
| Is work moving? | Active projects with evidence of progress, reached outcomes, stalled and unknown projects | Reached counts within moving. Paused projects are excluded. |
| Is the manager helping? | Helpful and unhelpful reviews, responses, proactive prompts and recurring problems | Acceptance and usefulness are independent. Silence is unreviewed. |

Keep feedback lightweight. An optional “Was this useful?” and a reason when it missed should be enough. Do not send a notification just to collect a metric.

In this trial, the same problem reported on two separate days within a week under one policy version produces a candidate experiment. Pick one to try. Record the change under a new version, compare the next review with the prior week and decide whether to keep, revise or undo it. Small samples and different workloads limit what a comparison can establish. Gotham should never rewrite its own objectives or expand its permissions based on a score.

For example, after repeated timing complaints, bundle nonurgent prompts into the next check-in. Look for fewer timing complaints without missing promises. Before testing this live, add a record of due and met commitments, notification delivery and policy changes. The current experiment proposes changes only.
