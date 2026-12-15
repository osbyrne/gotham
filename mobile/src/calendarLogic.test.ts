import { describe, expect, test } from 'bun:test'
import {
  buildCalendarTimeline,
  formatTimeRange,
  getVisibleDays,
  layoutDayEvents,
  startOfLocalDay,
} from './calendarLogic'
import type { MobileCalendarPayload } from './api'

function localSec(year: number, monthIndex: number, day: number, hour: number, minute = 0): number {
  return Math.floor(new Date(year, monthIndex, day, hour, minute, 0, 0).getTime() / 1000)
}

function localIso(year: number, monthIndex: number, day: number, hour: number, minute = 0): string {
  const d = new Date(year, monthIndex, day, hour, minute, 0, 0)
  const pad = (n: number) => String(n).padStart(2, '0')
  const off = -d.getTimezoneOffset()
  const sign = off >= 0 ? '+' : '-'
  const abs = Math.abs(off)
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}:00${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`
}

describe('calendarLogic', () => {
  test('getVisibleDays returns 1, 3, or 7 days with Monday-aligned week', () => {
    // 2026-12-16 is a Wednesday
    const wedNoon = localSec(2026, 11, 16, 12, 0)
    const dayRes = getVisibleDays('day', 0, wedNoon)
    expect(dayRes.days).toHaveLength(1)
    expect(dayRes.days[0].isToday).toBe(true)

    const threeRes = getVisibleDays('three_day', 0, wedNoon)
    expect(threeRes.days).toHaveLength(3)
    expect(threeRes.days[0].isToday).toBe(true)

    const weekRes = getVisibleDays('week', 0, wedNoon)
    expect(weekRes.days).toHaveLength(7)
    expect(weekRes.days[0].date.getDay()).toBe(1) // Monday
    expect(weekRes.days[2].isToday).toBe(true) // Wednesday
  })

  test('splits overnight sleep across days and estimates patterns on unrecorded days', () => {
    const nowSec = localSec(2026, 11, 15, 14, 0)
    const payload: MobileCalendarPayload = {
      entries: [
        {
          id: 1,
          start_ts: localSec(2026, 11, 15, 9, 0),
          end_ts: localSec(2026, 11, 15, 11, 30),
          category: 'focus',
          title: 'Build calendar',
          project: 'gotham',
          notes: '',
          source: 'manual',
          external_id: null,
        },
      ],
      browser_samples: [],
      active_focus: null,
      history_entries: [
        {
          id: 1,
          start_ts: localSec(2026, 11, 15, 9, 0),
          end_ts: localSec(2026, 11, 15, 11, 30),
          category: 'focus',
          title: 'Build calendar',
          project: 'gotham',
          notes: '',
          source: 'manual',
          external_id: null,
        },
      ],
      history_browser_minutes: [],
      sleep_schedule: {
        sample_count: 3,
        typical_bedtime: '23:30',
        typical_wake_time: '07:30',
        avg_duration_minutes: 480,
        avg_breathing_bpm: 14.2,
      },
      sleep_sessions: [
        {
          id: 10,
          external_id: 'sleep-1',
          started_at: localIso(2026, 11, 14, 23, 30),
          ended_at: localIso(2026, 11, 15, 7, 30),
          duration_minutes: 480,
          mode: 'audio_breathing',
          breathing_enabled: true,
          avg_breathing_bpm: 14.2,
        },
      ],
      meals: [
        {
          id: 20,
          external_id: 'meal-1',
          eaten_at: localIso(2026, 11, 15, 12, 30),
          mime_type: 'image/jpeg',
          note: 'Ramen',
          status: 'analyzed',
          summary: 'Tonkotsu ramen',
          items: [],
          calories_kcal: 680,
          protein_g: 32,
          carbs_g: 74,
          fat_g: 24,
        },
      ],
    }

    // Check today (Dec 15) + tomorrow (Dec 16) in 3-day view
    const res = buildCalendarTimeline({
      mode: 'three_day',
      anchorOffsetDays: 0,
      nowSec,
      showEstimated: true,
      payload,
    })

    const today = res.days[0]
    const tomorrow = res.days[1]

    // Today has recorded sleep (00:00-07:30), recorded activity (09:00-11:30), recorded meal (12:30-13:00)
    const todayRecordedSleep = today.events.filter((e) => e.kind === 'sleep' && !e.estimated)
    expect(todayRecordedSleep).toHaveLength(1)
    expect(formatTimeRange(todayRecordedSleep[0].startSec, todayRecordedSleep[0].endSec)).toBe(
      '00:00 - 07:30',
    )

    const todayMeals = today.events.filter((e) => e.kind === 'eating')
    expect(todayMeals).toHaveLength(1)
    expect(todayMeals[0].estimated).toBe(false)
    expect(todayMeals[0].title).toBe('Tonkotsu ramen')

    // Tomorrow has no recorded data, so it should show estimated sleep, estimated lunch, and estimated activity
    const tmrEstSleep = tomorrow.events.filter((e) => e.kind === 'sleep' && e.estimated)
    const tmrEstMeals = tomorrow.events.filter((e) => e.kind === 'eating' && e.estimated)
    const tmrEstActivity = tomorrow.events.filter((e) => e.kind === 'activity' && e.estimated)
    expect(tmrEstSleep.length).toBeGreaterThanOrEqual(2) // morning wake + evening bedtime
    expect(tmrEstMeals).toHaveLength(1)
    expect(tmrEstMeals[0].title).toBe('Est. Lunch')
    expect(tmrEstActivity.length).toBeGreaterThanOrEqual(1)

    // Summary reflects learned patterns
    expect(res.patternSummary.sleepWindow).toBe('23:30 - 07:30')
    expect(res.patternSummary.mealWindows[0]?.label).toBe('Lunch')
  })

  test('layoutDayEvents packs overlapping events into side-by-side lanes', () => {
    const base = Math.floor(startOfLocalDay(new Date(2026, 11, 15)).getTime() / 1000)
    const laidOut = layoutDayEvents([
      {
        id: 'a',
        kind: 'activity',
        estimated: false,
        startSec: base + 12 * 3600,
        endSec: base + 14 * 3600,
        title: 'Work',
        subtitle: '',
        details: [],
        sourceLabel: 'Calendar',
      },
      {
        id: 'b',
        kind: 'eating',
        estimated: false,
        startSec: base + 12 * 3600 + 1800,
        endSec: base + 13 * 3600,
        title: 'Lunch',
        subtitle: '',
        details: [],
        sourceLabel: 'Meal',
      },
    ])

    expect(laidOut).toHaveLength(2)
    expect(laidOut[0].laneCount).toBe(2)
    expect(laidOut[1].laneCount).toBe(2)
    expect(laidOut[0].lane).not.toBe(laidOut[1].lane)
  })
})
