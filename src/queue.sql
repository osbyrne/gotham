WITH candidates AS (
 SELECT task.*, project.paused, goal.status AS progress,
    coalesce(task.deferred > :today,0) AS later,
    CASE
      WHEN started IS NOT NULL THEN 0
      WHEN due <= :today THEN 1
      WHEN priority THEN 2
      WHEN :capacity IS NULL OR minutes <= :capacity THEN 3
      ELSE 4 END AS tier,
    (SELECT max(other.done) FROM task other WHERE other.project=task.project) AS last_done
 FROM task JOIN project ON task.project=project.name
 LEFT JOIN goal ON goal.project=project.name AND goal.week=date(:today,'-6 days','weekday 1')
)
SELECT *, CASE tier
  WHEN 0 THEN 'You started this task. Finish it or pause before switching.'
  WHEN 1 THEN 'This is due today or overdue. Check the commitment before taking on more work.'
  WHEN 2 THEN 'You marked this as a priority.'
  WHEN 4 THEN 'No task fits this time window. Try reducing the scope.'
  ELSE CASE
    WHEN progress='stalled' THEN 'You marked this project as stalled this week.'
    WHEN :capacity IS NOT NULL THEN 'This fits the time you have available.'
    WHEN source='Suggestion' THEN 'This is a starting point for your project. No higher priority commitment is ready.'
    WHEN last_done IS NULL THEN 'No completed work recorded for this project yet.'
    ELSE 'This is the next available task after checking project progress and due dates.' END
  END AS reason
FROM candidates
ORDER BY done IS NOT NULL, done DESC, paused, later, tier,
  CASE WHEN tier=1 THEN due END, priority DESC,
  source='Suggestion', CASE progress WHEN 'stalled' THEN 0 WHEN 'reached' THEN 2 ELSE 1 END,
  last_done, due IS NULL, due, id
