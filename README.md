# Gotham

Gotham should make it easier to choose what deserves my attention and keep several projects moving in parallel. Its first screen should answer “What’s the next decision to make or thing to do?” Everything here is a working proposal. The only runnable piece so far is the [manager metrics experiment](experiments/manager/metrics.sql).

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

The central question is whether choosing work gets easier while active projects keep moving. A fast choice that neglects a project is a reason to investigate. The [experiment](experiments/manager) tracks three kinds of evidence.

| Question | Measure | Interpretation |
| --- | --- | --- |
| Is choosing easier? | Mean reported seconds to choose and number of timed choices | Optional samples. Missing times stay unknown. |
| Is work moving? | Active projects with evidence of progress, reached outcomes, stalled and unknown projects | Reached counts within moving. Paused projects are excluded. |
| Is the manager helping? | Helpful and unhelpful reviews, responses, proactive prompts and recurring problems | Acceptance and usefulness are independent. Silence is unreviewed. |

Keep feedback lightweight. An optional “Was this useful?” and a reason when it missed should be enough. Do not send a notification just to collect a metric.

In this trial, the same problem reported on two separate days within a week under one policy version produces a candidate experiment. Pick one to try. Record the change under a new version, compare the next review with the prior week and decide whether to keep, revise or undo it. Small samples and different workloads limit what a comparison can establish. Gotham should never rewrite its own objectives or expand its permissions based on a score.

For example, after repeated timing complaints, bundle nonurgent prompts into the next check-in. Look for fewer timing complaints without missing promises. Before testing this live, add a record of due and met commitments, notification delivery and policy changes. The current experiment proposes changes only.

## Run the experiment

From the repository root with a recent SQLite shell, run

```sh
cd experiments/manager
sqlite3 :memory: < demo.sql
sqlite3 :memory: < test.sql
```

Both commands use fictional records in memory. They do not connect to accounts, write a persistent database or start background services. The SQL can be evaluated independently of the eventual Rust core and mobile interface.
