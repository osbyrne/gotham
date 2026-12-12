.bail on
.open :memory:
.read metrics.sql
.read example.sql
CREATE TEMP TABLE check_result (description TEXT, passed INTEGER NOT NULL CHECK (passed = 1));
INSERT INTO check_result VALUES
('Separate evidence from activity', (SELECT active=4 AND moving=2 AND reached=1 AND stalled=1 AND unknown=1 FROM weekly_progress)),
('Missing reviews do not count as negative ratings', (SELECT reviewed=4 AND helpful=2 AND unhelpful=2 AND interactions=5 AND responses=4 FROM manager_review)),
('Only timed choices contribute to the mean', (SELECT timed_choices=2 AND mean_choice_seconds=60 AND proactive_prompts=3 FROM manager_review)),
('A pattern proposes one experiment', (SELECT count(*)=1 AND min(problem)='timing' AND min(days_reported)=2 FROM proposed_change));

UPDATE interaction SET day='2026-12-08' WHERE id='d';
INSERT INTO check_result VALUES ('One bad day is not a pattern', NOT EXISTS (SELECT 1 FROM proposed_change));
UPDATE interaction SET day='2026-12-13', policy='v2', choice_seconds=NULL WHERE id='d';
INSERT INTO check_result VALUES
('Separate policy revisions', NOT EXISTS (SELECT 1 FROM proposed_change)),
('Sunday belongs to the preceding Monday', (SELECT week='2026-12-07' AND mean_choice_seconds IS NULL FROM manager_review WHERE policy='v2'));
UPDATE interaction SET day='2026-12-14', policy='v1' WHERE id='d';
INSERT INTO check_result VALUES ('Separate weeks', NOT EXISTS (SELECT 1 FROM proposed_change));

INSERT OR IGNORE INTO goal VALUES
('2026-12-07', 'No evidence', 'Test', 'advanced', ' '),
('2026-12-08', 'Wrong weekday', 'Test', 'unknown', NULL),
('2026-12-07', 'Break', 'Test', 'paused', NULL);
INSERT OR IGNORE INTO interaction SELECT id, day, project, policy, role, kind, prompt, rationale, delivery, response, review, problem, choice_seconds FROM interaction;
INSERT INTO check_result VALUES
('Reject invalid outcomes and exclude pauses', (SELECT count(*)=5 FROM goal) AND (SELECT active=4 FROM weekly_progress)),
('Repeated device delivery is counted once', (SELECT count(*)=5 FROM interaction));
SELECT count(*) || ' checks passed' FROM check_result;
