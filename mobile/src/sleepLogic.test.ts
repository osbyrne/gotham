import { describe, expect, test } from 'bun:test'
import {
  formatBpm,
  formatClockWindow,
  formatDurationMinutes,
  formatRegularity,
  isWithinClockWindow,
  shiftIsoMinutes,
} from './sleepLogic'

describe('sleepLogic', () => {
  test('formats durations, BPM, regularity, and clock windows', () => {
    expect(formatDurationMinutes(465)).toBe('7h 45m')
    expect(formatDurationMinutes(35)).toBe('35m')
    expect(formatDurationMinutes(null)).toBe('--')
    expect(formatBpm(14.26)).toBe('14.3 bpm')
    expect(formatRegularity(0.874)).toBe('87%')
    expect(formatClockWindow(22, 30, 7, 15)).toBe('22:30 - 07:15')
  })

  test('checks overnight and same-day armed bedtime windows', () => {
    // 22:30 to 07:00
    expect(isWithinClockWindow(23 * 60, 22, 30, 7, 0)).toBe(true)
    expect(isWithinClockWindow(3 * 60, 22, 30, 7, 0)).toBe(true)
    expect(isWithinClockWindow(14 * 60, 22, 30, 7, 0)).toBe(false)
    // 01:00 to 06:30
    expect(isWithinClockWindow(2 * 60, 1, 0, 6, 30)).toBe(true)
    expect(isWithinClockWindow(23 * 60, 1, 0, 6, 30)).toBe(false)
  })

  test('shifts eating timestamps cleanly by minutes', () => {
    const base = '2026-12-14T12:30:00+01:00'
    const shifted = shiftIsoMinutes(base, -30)
    const diffMs = new Date(base).getTime() - new Date(shifted).getTime()
    expect(diffMs).toBe(30 * 60_000)
  })
})
