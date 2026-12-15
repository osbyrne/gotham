import type {
  ActiveFocusRecord,
  BrowserSampleRecord,
  CalendarEntryRecord,
  MealRecord,
  MobileCalendarPayload,
  PendingMealUpload,
} from './api'
import type { SleepScheduleEstimate, SleepSessionRecord } from './sleepLogic'

export type PatternKind = 'activity' | 'eating' | 'sleep'
export type CalendarViewMode = 'day' | 'three_day' | 'week'

export interface CalendarEventBlock {
  id: string
  kind: PatternKind
  estimated: boolean
  startSec: number
  endSec: number
  title: string
  subtitle: string
  details: string[]
  sourceLabel: string
  lane: number
  laneCount: number
}

export interface CalendarDayColumn {
  dayStartSec: number
  dayEndSec: number
  isoDate: string
  date: Date
  weekdayShort: string
  dayNumber: number
  isToday: boolean
  events: CalendarEventBlock[]
  totalsByKind: Record<PatternKind, number>
}

export interface PatternSummary {
  sleepWindow: string | null
  sleepAvgMinutes: number | null
  sleepSampleCount: number
  mealWindows: { label: string; time: string; count: number; avgCalories: number | null }[]
  activeWindows: { startMinute: number; endMinute: number; label: string }[]
}

export interface CalendarBuildInput {
  mode: CalendarViewMode
  anchorOffsetDays: number
  nowSec: number
  showEstimated: boolean
  payload: MobileCalendarPayload | null
  fallbackSleepSessions?: SleepSessionRecord[]
  fallbackSleepSchedule?: SleepScheduleEstimate | null
  fallbackMeals?: MealRecord[]
  pendingSleep?: SleepSessionRecord[]
  pendingMeals?: PendingMealUpload[]
}

export interface CalendarBuildResult {
  days: CalendarDayColumn[]
  rangeStartSec: number
  rangeEndSec: number
  rangeLabel: string
  patternSummary: PatternSummary
  totalsByKind: Record<PatternKind, number>
}

const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

const MEAL_DURATION_SEC = 30 * 60
const BROWSER_MERGE_GAP_SEC = 10 * 60
const MIN_BROWSER_BLOCK_SEC = 15 * 60

const CATEGORY_LABELS: Record<string, string> = {
  focus: 'Focus',
  work: 'Work',
  communication: 'Communication',
  browsing: 'Browsing',
  personal: 'Personal',
  health: 'Health',
  rest: 'Rest',
  sleep: 'Sleep',
  unknown: 'Activity',
}

export function startOfLocalDay(date: Date): Date {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate(), 0, 0, 0, 0)
}

export function toIsoDate(date: Date): string {
  const y = date.getFullYear()
  const m = String(date.getMonth() + 1).padStart(2, '0')
  const d = String(date.getDate()).padStart(2, '0')
  return `${y}-${m}-${d}`
}

export function parseIsoToSec(iso: string | null | undefined): number | null {
  if (!iso) return null
  const ms = Date.parse(iso)
  if (!Number.isFinite(ms)) return null
  return Math.floor(ms / 1000)
}

export function parseClockMinutes(clock: string | null | undefined): number | null {
  if (!clock) return null
  const parts = clock.trim().split(':')
  if (parts.length < 2) return null
  const h = Number(parts[0])
  const m = Number(parts[1])
  if (!Number.isFinite(h) || !Number.isFinite(m)) return null
  if (h < 0 || h > 23 || m < 0 || m > 59) return null
  return Math.floor(h) * 60 + Math.floor(m)
}

export function formatMinutesClock(minutes: number): string {
  const wrapped = ((Math.round(minutes) % 1440) + 1440) % 1440
  const h = Math.floor(wrapped / 60)
  const m = wrapped % 60
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
}

export function formatTimeRange(startSec: number, endSec: number): string {
  const s = new Date(startSec * 1000)
  const e = new Date(endSec * 1000)
  const fmt = (d: Date) =>
    `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
  const endText =
    e.getHours() === 0 && e.getMinutes() === 0 && endSec > startSec ? '24:00' : fmt(e)
  return `${fmt(s)} - ${endText}`
}

export function formatDurationCompact(seconds: number): string {
  const mins = Math.max(0, Math.round(seconds / 60))
  const h = Math.floor(mins / 60)
  const m = mins % 60
  if (h === 0) return `${m}m`
  if (m === 0) return `${h}h`
  return `${h}h ${m}m`
}

export function getVisibleDays(
  mode: CalendarViewMode,
  anchorOffsetDays: number,
  nowSec: number,
): { days: { date: Date; startSec: number; endSec: number; iso: string; isToday: boolean }[]; rangeLabel: string } {
  const today = startOfLocalDay(new Date(nowSec * 1000))
  const todayIso = toIsoDate(today)
  const anchor = new Date(today)
  anchor.setDate(anchor.getDate() + anchorOffsetDays)

  let startDate = new Date(anchor)
  let count = 1
  if (mode === 'three_day') {
    count = 3
  } else if (mode === 'week') {
    count = 7
    const dayOfWeek = anchor.getDay()
    const mondayShift = dayOfWeek === 0 ? -6 : 1 - dayOfWeek
    startDate.setDate(startDate.getDate() + mondayShift)
  }

  const days = Array.from({ length: count }, (_, idx) => {
    const d = new Date(startDate)
    d.setDate(startDate.getDate() + idx)
    const next = new Date(d)
    next.setDate(d.getDate() + 1)
    const iso = toIsoDate(d)
    return {
      date: d,
      startSec: Math.floor(d.getTime() / 1000),
      endSec: Math.floor(next.getTime() / 1000),
      iso,
      isToday: iso === todayIso,
    }
  })

  const first = days[0].date
  const last = days[days.length - 1].date
  let rangeLabel: string
  if (count === 1) {
    rangeLabel = `${WEEKDAYS[first.getDay()]}, ${MONTHS[first.getMonth()]} ${first.getDate()}`
  } else if (first.getMonth() === last.getMonth()) {
    rangeLabel = `${MONTHS[first.getMonth()]} ${first.getDate()} - ${last.getDate()}, ${last.getFullYear()}`
  } else {
    rangeLabel = `${MONTHS[first.getMonth()]} ${first.getDate()} - ${MONTHS[last.getMonth()]} ${last.getDate()}`
  }

  return { days, rangeLabel }
}

function circularMeanMinutes(values: number[]): number | null {
  if (values.length === 0) return null
  let sinSum = 0
  let cosSum = 0
  for (const mins of values) {
    const rad = (mins / 1440) * Math.PI * 2
    sinSum += Math.sin(rad)
    cosSum += Math.cos(rad)
  }
  const angle = Math.atan2(sinSum / values.length, cosSum / values.length)
  let mins = Math.round((angle / (Math.PI * 2)) * 1440)
  if (mins < 0) mins += 1440
  return mins % 1440
}

function mealBucketLabel(minuteOfDay: number): { key: string; label: string } {
  if (minuteOfDay >= 5 * 60 && minuteOfDay < 11 * 60) {
    return { key: 'breakfast', label: 'Breakfast' }
  }
  if (minuteOfDay >= 11 * 60 && minuteOfDay < 15 * 60 + 30) {
    return { key: 'lunch', label: 'Lunch' }
  }
  if (minuteOfDay >= 15 * 60 + 30 && minuteOfDay < 18 * 60) {
    return { key: 'snack', label: 'Snack' }
  }
  return { key: 'dinner', label: 'Dinner' }
}

interface RawInterval {
  id: string
  kind: PatternKind
  estimated: boolean
  startSec: number
  endSec: number
  title: string
  subtitle: string
  details: string[]
  sourceLabel: string
}

function overlapsAny(
  startSec: number,
  endSec: number,
  existing: { startSec: number; endSec: number }[],
  padSec = 0,
): boolean {
  for (const item of existing) {
    if (startSec < item.endSec + padSec && endSec > item.startSec - padSec) {
      return true
    }
  }
  return false
}

function subtractIntervals(
  startSec: number,
  endSec: number,
  blockers: { startSec: number; endSec: number }[],
): { startSec: number; endSec: number }[] {
  let pieces = [{ startSec, endSec }]
  for (const b of blockers) {
    const next: { startSec: number; endSec: number }[] = []
    for (const p of pieces) {
      if (b.endSec <= p.startSec || b.startSec >= p.endSec) {
        next.push(p)
      } else {
        if (b.startSec > p.startSec) {
          next.push({ startSec: p.startSec, endSec: b.startSec })
        }
        if (b.endSec < p.endSec) {
          next.push({ startSec: b.endSec, endSec: p.endSec })
        }
      }
    }
    pieces = next
    if (pieces.length === 0) break
  }
  return pieces.filter((p) => p.endSec - p.startSec >= 10 * 60)
}

function buildBrowserActivityBlocks(
  samples: BrowserSampleRecord[],
  coveredActivity: { startSec: number; endSec: number }[],
): RawInterval[] {
  if (samples.length === 0) return []
  const sorted = [...samples].sort((a, b) => a.minute - b.minute)
  const clusters: { startSec: number; endSec: number; hosts: Map<string, number> }[] = []

  for (const s of sorted) {
    const startSec = s.minute * 60
    const endSec = startSec + 60
    const prev = clusters[clusters.length - 1]
    if (prev && startSec - prev.endSec <= BROWSER_MERGE_GAP_SEC) {
      prev.endSec = Math.max(prev.endSec, endSec)
      prev.hosts.set(s.host, (prev.hosts.get(s.host) ?? 0) + 1)
    } else {
      const hosts = new Map<string, number>()
      hosts.set(s.host, 1)
      clusters.push({ startSec, endSec, hosts })
    }
  }

  const out: RawInterval[] = []
  for (let i = 0; i < clusters.length; i++) {
    const c = clusters[i]
    const visualEnd = Math.max(c.endSec, c.startSec + MIN_BROWSER_BLOCK_SEC)
    const pieces = subtractIntervals(c.startSec, visualEnd, coveredActivity)
    const topHosts = Array.from(c.hosts.entries())
      .sort((a, b) => b[1] - a[1])
      .slice(0, 3)
      .map(([h]) => h)
    const hostSummary = topHosts.join(', ')

    for (let j = 0; j < pieces.length; j++) {
      const p = pieces[j]
      out.push({
        id: `browser-${c.startSec}-${i}-${j}`,
        kind: 'activity',
        estimated: false,
        startSec: p.startSec,
        endSec: p.endSec,
        title: topHosts[0] ? `Activity · ${topHosts[0]}` : 'Recorded activity',
        subtitle: hostSummary || 'Browser activity',
        details: [
          `Source: Browser capture`,
          ...(topHosts.length > 0 ? [`Top sites: ${hostSummary}`] : []),
        ],
        sourceLabel: 'Browser',
      })
    }
  }
  return out
}

function estimateSleepPattern(
  sleepSessions: SleepSessionRecord[],
  sleepSchedule: SleepScheduleEstimate | null | undefined,
  historyEntries: CalendarEntryRecord[],
): { startMinute: number; endMinute: number; avgMinutes: number; sampleCount: number } | null {
  const schedBed = parseClockMinutes(sleepSchedule?.typical_bedtime)
  const schedWake = parseClockMinutes(sleepSchedule?.typical_wake_time)
  if (schedBed !== null && schedWake !== null && (sleepSchedule?.sample_count ?? 0) > 0) {
    const avgMinutes =
      sleepSchedule?.avg_duration_minutes ??
      (schedWake > schedBed ? schedWake - schedBed : 1440 - schedBed + schedWake)
    return {
      startMinute: schedBed,
      endMinute: schedWake,
      avgMinutes,
      sampleCount: sleepSchedule?.sample_count ?? sleepSessions.length,
    }
  }

  const beds: number[] = []
  const wakes: number[] = []
  const durations: number[] = []

  for (const s of sleepSessions) {
    const startSec = parseIsoToSec(s.started_at)
    const endSec = parseIsoToSec(s.ended_at)
    if (startSec === null || endSec === null || endSec <= startSec) continue
    const sd = new Date(startSec * 1000)
    const ed = new Date(endSec * 1000)
    beds.push(sd.getHours() * 60 + sd.getMinutes())
    wakes.push(ed.getHours() * 60 + ed.getMinutes())
    durations.push(Math.round((endSec - startSec) / 60))
  }

  if (beds.length === 0) {
    for (const e of historyEntries) {
      if (e.category !== 'sleep' || e.end_ts <= e.start_ts) continue
      const sd = new Date(e.start_ts * 1000)
      const ed = new Date(e.end_ts * 1000)
      beds.push(sd.getHours() * 60 + sd.getMinutes())
      wakes.push(ed.getHours() * 60 + ed.getMinutes())
      durations.push(Math.round((e.end_ts - e.start_ts) / 60))
    }
  }

  const startMinute = circularMeanMinutes(beds)
  const endMinute = circularMeanMinutes(wakes)
  if (startMinute === null || endMinute === null) return null

  const avgMinutes = Math.round(durations.reduce((a, b) => a + b, 0) / durations.length)
  return { startMinute, endMinute, avgMinutes, sampleCount: durations.length }
}

function estimateMealPatterns(
  meals: MealRecord[],
  pendingMeals: PendingMealUpload[],
): { label: string; minuteOfDay: number; count: number; avgCalories: number | null }[] {
  const buckets = new Map<
    string,
    { label: string; minutes: number[]; calories: number[] }
  >()

  const pushMeal = (iso: string, calories: number | null | undefined) => {
    const sec = parseIsoToSec(iso)
    if (sec === null) return
    const d = new Date(sec * 1000)
    const min = d.getHours() * 60 + d.getMinutes()
    const bucket = mealBucketLabel(min)
    const entry = buckets.get(bucket.key) ?? {
      label: bucket.label,
      minutes: [],
      calories: [],
    }
    entry.minutes.push(min)
    if (calories != null && Number.isFinite(calories) && calories > 0) {
      entry.calories.push(calories)
    }
    buckets.set(bucket.key, entry)
  }

  for (const m of meals) pushMeal(m.eaten_at, m.calories_kcal)
  for (const p of pendingMeals) pushMeal(p.eaten_at, null)

  const results: { label: string; minuteOfDay: number; count: number; avgCalories: number | null }[] = []
  for (const entry of buckets.values()) {
    const sorted = [...entry.minutes].sort((a, b) => a - b)
    const median = sorted[Math.floor(sorted.length / 2)]
    const avgCalories =
      entry.calories.length > 0
        ? Math.round(entry.calories.reduce((a, b) => a + b, 0) / entry.calories.length)
        : null
    results.push({
      label: entry.label,
      minuteOfDay: median,
      count: entry.minutes.length,
      avgCalories,
    })
  }
  return results.sort((a, b) => a.minuteOfDay - b.minuteOfDay)
}

function estimateActivityWindows(
  historyEntries: CalendarEntryRecord[],
  historyBrowserMinutes: number[],
): { startMinute: number; endMinute: number; label: string }[] {
  const BUCKET_MINS = 30
  const BUCKET_COUNT = 1440 / BUCKET_MINS
  const activeDaysByBucket: Set<string>[] = Array.from({ length: BUCKET_COUNT }, () => new Set())
  const allActiveDays = new Set<string>()

  const markTimestamp = (sec: number) => {
    const d = new Date(sec * 1000)
    const iso = toIsoDate(d)
    allActiveDays.add(iso)
    const bucket = Math.floor((d.getHours() * 60 + d.getMinutes()) / BUCKET_MINS)
    if (bucket >= 0 && bucket < BUCKET_COUNT) {
      activeDaysByBucket[bucket].add(iso)
    }
  }

  for (const e of historyEntries) {
    if (e.category === 'sleep' || e.category === 'unknown' || e.end_ts <= e.start_ts) continue
    const step = 15 * 60
    for (let t = e.start_ts; t < e.end_ts; t += step) {
      markTimestamp(t)
    }
  }

  for (const minute of historyBrowserMinutes) {
    markTimestamp(minute * 60)
  }

  const totalDays = allActiveDays.size
  if (totalDays === 0) return []

  const minHits = totalDays <= 2 ? 1 : Math.max(2, Math.ceil(totalDays * 0.3))
  const windows: { startMinute: number; endMinute: number; label: string }[] = []

  let runStart: number | null = null
  for (let i = 0; i <= BUCKET_COUNT; i++) {
    const active = i < BUCKET_COUNT && activeDaysByBucket[i].size >= minHits
    if (active && runStart === null) {
      runStart = i * BUCKET_MINS
    } else if (!active && runStart !== null) {
      const runEnd = i * BUCKET_MINS
      if (runEnd - runStart >= 30) {
        const label =
          runStart < 12 * 60
            ? 'Typical morning activity'
            : runStart < 17 * 60
              ? 'Typical afternoon activity'
              : 'Typical evening activity'
        windows.push({ startMinute: runStart, endMinute: runEnd, label })
      }
      runStart = null
    }
  }
  return windows
}

export function layoutDayEvents(raw: RawInterval[]): CalendarEventBlock[] {
  if (raw.length === 0) return []
  const sorted = [...raw].sort((a, b) => {
    if (a.startSec !== b.startSec) return a.startSec - b.startSec
    if (a.estimated !== b.estimated) return a.estimated ? 1 : -1
    return b.endSec - a.endSec
  })

  const positioned: CalendarEventBlock[] = []
  let cluster: RawInterval[] = []
  let clusterMaxEnd = -1

  const flushCluster = () => {
    if (cluster.length === 0) return
    const laneEnds: number[] = []
    const assigned: { item: RawInterval; lane: number }[] = []

    for (const item of cluster) {
      let lane = laneEnds.findIndex((end) => end <= item.startSec)
      if (lane === -1) {
        lane = laneEnds.length
        laneEnds.push(item.endSec)
      } else {
        laneEnds[lane] = item.endSec
      }
      assigned.push({ item, lane })
    }

    const laneCount = Math.max(1, laneEnds.length)
    for (const { item, lane } of assigned) {
      positioned.push({ ...item, lane, laneCount })
    }
    cluster = []
    clusterMaxEnd = -1
  }

  for (const item of sorted) {
    if (cluster.length > 0 && item.startSec >= clusterMaxEnd) {
      flushCluster()
    }
    cluster.push(item)
    clusterMaxEnd = Math.max(clusterMaxEnd, item.endSec)
  }
  flushCluster()
  return positioned
}

export function buildCalendarTimeline(input: CalendarBuildInput): CalendarBuildResult {
  const { days: visibleDays, rangeLabel } = getVisibleDays(
    input.mode,
    input.anchorOffsetDays,
    input.nowSec,
  )
  const rangeStartSec = visibleDays[0].startSec
  const rangeEndSec = visibleDays[visibleDays.length - 1].endSec

  const payload = input.payload
  const entries = payload?.entries ?? []
  const historyEntries = payload?.history_entries ?? entries
  const browserSamples = payload?.browser_samples ?? []
  const historyBrowserMinutes =
    payload?.history_browser_minutes ?? browserSamples.map((b) => b.minute)
  const activeFocus: ActiveFocusRecord | null = payload?.active_focus ?? null

  const sleepMap = new Map<string, SleepSessionRecord>()
  for (const s of input.fallbackSleepSessions ?? []) sleepMap.set(s.external_id, s)
  for (const s of payload?.sleep_sessions ?? []) sleepMap.set(s.external_id, s)
  for (const s of input.pendingSleep ?? []) sleepMap.set(s.external_id, s)
  const allSleepSessions = Array.from(sleepMap.values())

  const meals = payload?.meals ?? input.fallbackMeals ?? []
  const pendingMeals = input.pendingMeals ?? []
  const sleepSchedule = payload?.sleep_schedule ?? input.fallbackSleepSchedule ?? null

  const recorded: RawInterval[] = []
  const recordedSleepSpans: { startSec: number; endSec: number }[] = []
  const recordedActivitySpans: { startSec: number; endSec: number }[] = []
  const recordedMealCenters: number[] = []

  // 1. Recorded sleep sessions
  for (const s of allSleepSessions) {
    const startSec = parseIsoToSec(s.started_at)
    const endSec = parseIsoToSec(s.ended_at)
    if (startSec === null || endSec === null || endSec <= startSec) continue
    if (endSec <= rangeStartSec || startSec >= rangeEndSec) continue
    recordedSleepSpans.push({ startSec, endSec })

    const details = [
      `Duration: ${formatDurationCompact(endSec - startSec)}`,
      `Mode: ${s.mode.replace('_', ' ')}`,
    ]
    if (s.avg_breathing_bpm != null) {
      details.push(`Breathing: ${s.avg_breathing_bpm.toFixed(1)} bpm`)
    }
    if (s.notes) details.push(`Notes: ${s.notes}`)

    recorded.push({
      id: `sleep-${s.external_id}`,
      kind: 'sleep',
      estimated: false,
      startSec,
      endSec,
      title: 'Sleep',
      subtitle:
        s.avg_breathing_bpm != null
          ? `${formatDurationCompact(endSec - startSec)} · ${s.avg_breathing_bpm.toFixed(1)} bpm`
          : formatDurationCompact(endSec - startSec),
      details,
      sourceLabel: s.mode === 'audio_breathing' ? 'Breathing monitor' : 'Sleep tracker',
    })
  }

  // 2. Recorded calendar entries (activity + imported/manual sleep)
  for (const e of entries) {
    if (e.end_ts <= e.start_ts) continue
    if (e.end_ts <= rangeStartSec || e.start_ts >= rangeEndSec) continue
    if (e.category === 'sleep') {
      if (overlapsAny(e.start_ts, e.end_ts, recordedSleepSpans)) continue
      recordedSleepSpans.push({ startSec: e.start_ts, endSec: e.end_ts })
      recorded.push({
        id: `cal-sleep-${e.id}`,
        kind: 'sleep',
        estimated: false,
        startSec: e.start_ts,
        endSec: e.end_ts,
        title: e.title || 'Sleep',
        subtitle: formatDurationCompact(e.end_ts - e.start_ts),
        details: [
          `Duration: ${formatDurationCompact(e.end_ts - e.start_ts)}`,
          ...(e.notes ? [`Notes: ${e.notes}`] : []),
        ],
        sourceLabel: e.source === 'sleep_import' ? 'Imported sleep' : 'Manual log',
      })
    } else {
      recordedActivitySpans.push({ startSec: e.start_ts, endSec: e.end_ts })
      const catLabel = CATEGORY_LABELS[e.category] ?? 'Activity'
      recorded.push({
        id: `cal-${e.id}`,
        kind: 'activity',
        estimated: false,
        startSec: e.start_ts,
        endSec: e.end_ts,
        title: e.title || catLabel,
        subtitle: e.project ? `${catLabel} · ${e.project}` : catLabel,
        details: [
          `Category: ${catLabel}`,
          ...(e.project ? [`Project: ${e.project}`] : []),
          ...(e.notes ? [`Notes: ${e.notes}`] : []),
        ],
        sourceLabel: e.source === 'focus' ? 'Focus timer' : 'Calendar entry',
      })
    }
  }

  // 3. Active focus task
  if (activeFocus && input.nowSec > activeFocus.started) {
    const startSec = activeFocus.started
    const endSec = Math.max(input.nowSec, startSec + 15 * 60)
    if (endSec > rangeStartSec && startSec < rangeEndSec) {
      recordedActivitySpans.push({ startSec, endSec })
      recorded.push({
        id: `focus-live-${activeFocus.id}`,
        kind: 'activity',
        estimated: false,
        startSec,
        endSec,
        title: activeFocus.title || 'Active focus',
        subtitle: activeFocus.project ? `Live focus · ${activeFocus.project}` : 'Live focus',
        details: [
          'Currently active focus session',
          ...(activeFocus.project ? [`Project: ${activeFocus.project}`] : []),
        ],
        sourceLabel: 'Live focus',
      })
    }
  }

  // 4. Recorded browser activity samples
  const browserBlocks = buildBrowserActivityBlocks(browserSamples, recordedActivitySpans)
  for (const b of browserBlocks) {
    recordedActivitySpans.push({ startSec: b.startSec, endSec: b.endSec })
    recorded.push(b)
  }

  // 5. Recorded meals (server + pending offline)
  const seenMealExtIds = new Set<string>()
  for (const m of meals) {
    seenMealExtIds.add(m.external_id)
    const startSec = parseIsoToSec(m.eaten_at)
    if (startSec === null) continue
    const endSec = startSec + MEAL_DURATION_SEC
    if (endSec <= rangeStartSec || startSec >= rangeEndSec) continue
    recordedMealCenters.push(startSec)

    const d = new Date(startSec * 1000)
    const fallbackTitle = mealBucketLabel(d.getHours() * 60 + d.getMinutes()).label
    const title = (m.summary || m.note || fallbackTitle).trim()
    const macroBits: string[] = []
    if (m.calories_kcal != null) macroBits.push(`${m.calories_kcal} kcal`)
    if (m.protein_g != null) macroBits.push(`${Math.round(m.protein_g)}g P`)
    if (m.carbs_g != null) macroBits.push(`${Math.round(m.carbs_g)}g C`)
    if (m.fat_g != null) macroBits.push(`${Math.round(m.fat_g)}g F`)

    const details = [
      ...(macroBits.length > 0 ? [`Nutrition: ${macroBits.join(' · ')}`] : []),
      ...(m.note ? [`Note: ${m.note}`] : []),
      `Status: ${m.status}`,
    ]
    recorded.push({
      id: `meal-${m.id}`,
      kind: 'eating',
      estimated: false,
      startSec,
      endSec,
      title,
      subtitle: macroBits.length > 0 ? macroBits.slice(0, 2).join(' · ') : 'Logged meal',
      details,
      sourceLabel: 'Meal log',
    })
  }

  for (const pm of pendingMeals) {
    if (seenMealExtIds.has(pm.external_id)) continue
    const startSec = parseIsoToSec(pm.eaten_at)
    if (startSec === null) continue
    const endSec = startSec + MEAL_DURATION_SEC
    if (endSec <= rangeStartSec || startSec >= rangeEndSec) continue
    recordedMealCenters.push(startSec)

    const d = new Date(startSec * 1000)
    const fallbackTitle = mealBucketLabel(d.getHours() * 60 + d.getMinutes()).label
    recorded.push({
      id: `meal-pending-${pm.external_id}`,
      kind: 'eating',
      estimated: false,
      startSec,
      endSec,
      title: (pm.note || fallbackTitle).trim(),
      subtitle: 'Pending sync',
      details: ['Captured offline; waiting to sync for nutrition analysis.'],
      sourceLabel: 'Offline meal',
    })
  }

  // 6. Estimate patterns from recorded history
  const sleepPattern = estimateSleepPattern(allSleepSessions, sleepSchedule, historyEntries)
  const mealPatterns = estimateMealPatterns(meals, pendingMeals)
  const activityWindows = estimateActivityWindows(historyEntries, historyBrowserMinutes)

  const estimated: RawInterval[] = []
  if (input.showEstimated) {
    for (const day of visibleDays) {
      // Estimated sleep
      if (sleepPattern) {
        const spans: { startSec: number; endSec: number }[] = []
        if (sleepPattern.startMinute > sleepPattern.endMinute) {
          // Overnight wrap: morning wake segment [00:00 -> wake] and evening bedtime [bed -> 24:00]
          if (sleepPattern.endMinute > 0) {
            spans.push({
              startSec: day.startSec,
              endSec: day.startSec + sleepPattern.endMinute * 60,
            })
          }
          if (sleepPattern.startMinute < 1440) {
            spans.push({
              startSec: day.startSec + sleepPattern.startMinute * 60,
              endSec: day.endSec,
            })
          }
        } else if (sleepPattern.endMinute > sleepPattern.startMinute) {
          spans.push({
            startSec: day.startSec + sleepPattern.startMinute * 60,
            endSec: day.startSec + sleepPattern.endMinute * 60,
          })
        }

        const windowText = `${formatMinutesClock(sleepPattern.startMinute)} - ${formatMinutesClock(sleepPattern.endMinute)}`
        for (let idx = 0; idx < spans.length; idx++) {
          const pieces = subtractIntervals(spans[idx].startSec, spans[idx].endSec, recordedSleepSpans)
          for (let j = 0; j < pieces.length; j++) {
            const p = pieces[j]
            estimated.push({
              id: `est-sleep-${day.iso}-${idx}-${j}`,
              kind: 'sleep',
              estimated: true,
              startSec: p.startSec,
              endSec: p.endSec,
              title: 'Est. Sleep',
              subtitle: `Pattern · ${windowText}`,
              details: [
                `Estimated from ${sleepPattern.sampleCount} recorded sleep session(s).`,
                `Typical window: ${windowText} (${formatDurationCompact(sleepPattern.avgMinutes * 60)} avg)`,
              ],
              sourceLabel: 'Estimated pattern',
            })
          }
        }
      }

      // Estimated meals
      for (const mp of mealPatterns) {
        const startSec = day.startSec + mp.minuteOfDay * 60
        const endSec = Math.min(day.endSec, startSec + MEAL_DURATION_SEC)
        const hasNearbyRecordedMeal = recordedMealCenters.some(
          (ts) => Math.abs(ts - startSec) <= 90 * 60,
        )
        if (hasNearbyRecordedMeal) continue
        estimated.push({
          id: `est-meal-${day.iso}-${mp.label}`,
          kind: 'eating',
          estimated: true,
          startSec,
          endSec,
          title: `Est. ${mp.label}`,
          subtitle:
            mp.avgCalories != null
              ? `~${mp.avgCalories} kcal avg`
              : `Based on ${mp.count} meal(s)`,
          details: [
            `Estimated from ${mp.count} recorded ${mp.label.toLowerCase()} log(s).`,
            ...(mp.avgCalories != null ? [`Average energy: ~${mp.avgCalories} kcal`] : []),
          ],
          sourceLabel: 'Estimated pattern',
        })
      }

      // Estimated activity windows
      for (const aw of activityWindows) {
        const startSec = day.startSec + aw.startMinute * 60
        const endSec = day.startSec + aw.endMinute * 60
        const blockers = [...recordedActivitySpans, ...recordedSleepSpans]
        const pieces = subtractIntervals(startSec, endSec, blockers)
        for (let j = 0; j < pieces.length; j++) {
          const p = pieces[j]
          estimated.push({
            id: `est-act-${day.iso}-${aw.startMinute}-${j}`,
            kind: 'activity',
            estimated: true,
            startSec: p.startSec,
            endSec: p.endSec,
            title: 'Est. Activity',
            subtitle: aw.label,
            details: [
              'Estimated from your recent recorded activity and browsing hours.',
              `Typical window: ${formatMinutesClock(aw.startMinute)} - ${formatMinutesClock(aw.endMinute)}`,
            ],
            sourceLabel: 'Estimated pattern',
          })
        }
      }
    }
  }

  const allRaw = [...recorded, ...estimated]
  const totalByKind: Record<PatternKind, number> = {
    activity: 0,
    eating: 0,
    sleep: 0,
  }

  const days: CalendarDayColumn[] = visibleDays.map((d) => {
    const dayRaw: RawInterval[] = []
    const dayTotals: Record<PatternKind, number> = {
      activity: 0,
      eating: 0,
      sleep: 0,
    }

    for (const item of allRaw) {
      if (item.endSec <= d.startSec || item.startSec >= d.endSec) continue
      const clippedStart = Math.max(item.startSec, d.startSec)
      const clippedEnd = Math.min(item.endSec, d.endSec)
      if (clippedEnd <= clippedStart) continue

      dayRaw.push({
        ...item,
        id: `${item.id}-${d.iso}`,
        startSec: clippedStart,
        endSec: clippedEnd,
      })

      if (!item.estimated) {
        dayTotals[item.kind] += clippedEnd - clippedStart
        totalByKind[item.kind] += clippedEnd - clippedStart
      }
    }

    return {
      dayStartSec: d.startSec,
      dayEndSec: d.endSec,
      isoDate: d.iso,
      date: d.date,
      weekdayShort: WEEKDAYS[d.date.getDay()],
      dayNumber: d.date.getDate(),
      isToday: d.isToday,
      events: layoutDayEvents(dayRaw),
      totalsByKind: dayTotals,
    }
  })

  const patternSummary: PatternSummary = {
    sleepWindow: sleepPattern
      ? `${formatMinutesClock(sleepPattern.startMinute)} - ${formatMinutesClock(sleepPattern.endMinute)}`
      : null,
    sleepAvgMinutes: sleepPattern?.avgMinutes ?? null,
    sleepSampleCount: sleepPattern?.sampleCount ?? 0,
    mealWindows: mealPatterns.map((m) => ({
      label: m.label,
      time: formatMinutesClock(m.minuteOfDay),
      count: m.count,
      avgCalories: m.avgCalories,
    })),
    activeWindows: activityWindows,
  }

  return {
    days,
    rangeStartSec,
    rangeEndSec,
    rangeLabel,
    patternSummary,
    totalsByKind: totalByKind,
  }
}
