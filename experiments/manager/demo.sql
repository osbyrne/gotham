.bail on
.open :memory:
.read metrics.sql
.read example.sql
.headers on
.mode column
SELECT * FROM weekly_progress;
SELECT project, status, outcome FROM goal ORDER BY project;
SELECT * FROM manager_review;
SELECT problem, days_reported, experiment FROM proposed_change;
