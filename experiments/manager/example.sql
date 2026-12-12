-- Fictional records only. Dates, choices and results are examples.
INSERT INTO goal VALUES
('2026-12-07', 'Essor', 'Learn how one prospect reconciles payments', 'reached', 'Call notes reviewed'),
('2026-12-07', 'Helion', 'Obtain a workload from an engineer', 'advanced', 'Engineer agreed to share a case'),
('2026-12-07', 'WikiGems', 'Verify retry behavior', 'unknown', NULL),
('2026-12-07', 'UTXOwear', 'Compare two ad openings', 'stalled', NULL);

INSERT INTO interaction
(id, day, project, policy, role, kind, prompt, rationale, delivery, response, review, problem, choice_seconds)
VALUES
('a', '2026-12-07', 'Essor', 'v1', 'assistant', 'question', 'Did you promise a callback?', 'Task date is ambiguous', 'requested', 'answered', 'helpful', NULL, 40),
('b', '2026-12-08', 'UTXOwear', 'v1', 'coach', 'action', 'Review the openings now', 'Creative work is waiting', 'proactive', 'deferred', 'unhelpful', 'timing', NULL),
('c', '2026-12-09', 'Helion', 'v1', 'chief_of_staff', 'decision', 'Choose one workload to request', 'Waiting on an external reply', 'requested', 'accepted', 'helpful', NULL, 80),
('d', '2026-12-10', 'WikiGems', 'v1', 'assistant', 'action', 'Review the test results', 'Results arrived during a call', 'proactive', 'accepted', 'unhelpful', 'timing', NULL),
('e', '2026-12-11', 'Essor', 'v1', 'coach', 'question', 'What changed after the interview?', 'Weekly review', 'proactive', NULL, NULL, NULL, NULL);
