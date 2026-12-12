-- A week starts on Monday in the user's local calendar. One agreed outcome per
-- active project. Progress can happen without any intervention from Gotham.
CREATE TABLE goal (
    week TEXT NOT NULL CHECK (date(week, '+0 days') IS week AND strftime('%w', week) = '1'),
    project TEXT NOT NULL,
    outcome TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'unknown'
        CHECK (status IN ('unknown', 'stalled', 'advanced', 'reached', 'paused')),
    evidence TEXT,
    CHECK (status NOT IN ('advanced', 'reached') OR length(trim(coalesce(evidence, ''))) > 0),
    PRIMARY KEY (week, project)
) STRICT;

-- One stable id per interaction across devices. A retry or a second display of
-- the same notification must not count as another recommendation.
CREATE TABLE interaction (
    id TEXT PRIMARY KEY,
    day TEXT NOT NULL CHECK (date(day, '+0 days') IS day),
    week TEXT GENERATED ALWAYS AS (date(day, '-6 days', 'weekday 1')) STORED,
    project TEXT NOT NULL,
    policy TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('assistant', 'chief_of_staff', 'coach')),
    kind TEXT NOT NULL CHECK (kind IN ('question', 'action', 'decision')),
    prompt TEXT NOT NULL,
    rationale TEXT NOT NULL,
    delivery TEXT NOT NULL CHECK (delivery IN ('requested', 'proactive')),
    response TEXT CHECK (response IN ('accepted', 'answered', 'deferred', 'declined')),
    review TEXT CHECK (review IN ('helpful', 'neutral', 'unhelpful')),
    problem TEXT CHECK (problem IN ('timing', 'stale_context', 'priority', 'too_large', 'repetition')),
    -- Optional user-reported time from asking "what next?" to choosing work.
    -- Time away from the screen is not measured as indecision.
    choice_seconds INTEGER CHECK (choice_seconds >= 0)
) STRICT;

CREATE VIEW weekly_progress AS
SELECT week,
    count(*) FILTER (WHERE status <> 'paused') AS active,
    count(*) FILTER (WHERE status IN ('advanced', 'reached')) AS moving,
    count(*) FILTER (WHERE status = 'reached') AS reached,
    count(*) FILTER (WHERE status = 'stalled') AS stalled,
    count(*) FILTER (WHERE status = 'unknown') AS unknown
FROM goal GROUP BY week;

-- Return the denominators. A missing review is neither approval nor rejection.
CREATE VIEW manager_review AS
SELECT week, policy,
    count(*) AS interactions,
    count(*) FILTER (WHERE delivery = 'proactive') AS proactive_prompts,
    count(response) AS responses,
    count(review) AS reviewed,
    count(*) FILTER (WHERE review = 'helpful') AS helpful,
    count(*) FILTER (WHERE review = 'unhelpful') AS unhelpful,
    count(choice_seconds) AS timed_choices,
    round(avg(choice_seconds), 1) AS mean_choice_seconds
FROM interaction GROUP BY week, policy;

-- Only explicit feedback on separate days can start a proposed experiment.
-- Two days is a trial setting, not a significance threshold.
CREATE VIEW proposed_change AS
SELECT week, policy, problem, count(DISTINCT day) AS days_reported,
    CASE problem
        WHEN 'timing' THEN 'Bundle nonurgent prompts into the next check-in.'
        WHEN 'stale_context' THEN 'Refresh the source before suggesting a follow-up.'
        WHEN 'priority' THEN 'Ask which commitment takes precedence before planning.'
        WHEN 'too_large' THEN 'Offer the smallest independently useful first step.'
        WHEN 'repetition' THEN 'Wait for new evidence before raising a deferred item again.'
    END AS experiment
FROM interaction
WHERE problem IS NOT NULL
GROUP BY week, policy, problem
HAVING count(DISTINCT day) >= 2;
