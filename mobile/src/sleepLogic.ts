export interface SleepSample {
  t: string
  bpm?: number | null
  db?: number | null
  stillness?: number | null
}

export interface SleepSessionRecord {
  id?: number
  external_id: string
  started_at: string
  ended_at: string
  duration_minutes: number
  mode: 'passive' | 'audio_breathing' | 'manual'
  breathing_enabled: boolean | number
  avg_breathing_bpm?: number | null
  min_breathing_bpm?: number | null
  max_breathing_bpm?: number | null
  breathing_regularity?: number | null
  disturbance_count?: number
  pause_event_count?: number
  ambient_db_avg?: number | null
  confidence?: number
  notes?: string
  samples?: SleepSample[]
}

export interface SleepScheduleEstimate {
  sample_count: number
  typical_bedtime: string | null
  typical_wake_time: string | null
  avg_duration_minutes: number | null
  avg_breathing_bpm: number | null
}

export function formatDurationMinutes(minutes: number | null | undefined): string {
  if (minutes == null || !Number.isFinite(minutes)) return '--'
  const total = Math.max(0, Math.round(minutes))
  const h = Math.floor(total / 60)
  const m = total % 60
  return h > 0 ? `${h}h ${m}m` : `${m}m`
}

export function formatBpm(bpm: number | null | undefined): string {
  if (bpm == null || !Number.isFinite(bpm)) return '--'
  return `${bpm.toFixed(1)} bpm`
}

export function formatRegularity(regularity: number | null | undefined): string {
  if (regularity == null || !Number.isFinite(regularity)) return '--'
  return `${Math.round(Math.max(0, Math.min(1, regularity)) * 100)}%`
}

export function formatClockWindow(startHour: number, startMinute: number, endHour: number, endMinute: number): string {
  const pad = (n: number) => String(Math.max(0, Math.floor(n))).padStart(2, '0')
  return `${pad(startHour)}:${pad(startMinute)} - ${pad(endHour)}:${pad(endMinute)}`
}

export function isWithinClockWindow(
  minuteOfDay: number,
  startHour: number,
  startMinute: number,
  endHour: number,
  endMinute: number,
): boolean {
  const start = startHour * 60 + startMinute
  const end = endHour * 60 + endMinute
  if (start <= end) {
    return minuteOfDay >= start && minuteOfDay <= end
  }
  return minuteOfDay >= start || minuteOfDay <= end
}

export function formatShortTimestamp(iso: string | null | undefined): string {
  if (!iso) return '--'
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
  const hh = String(d.getHours()).padStart(2, '0')
  const mm = String(d.getMinutes()).padStart(2, '0')
  return `${months[d.getMonth()]} ${d.getDate()}, ${hh}:${mm}`
}

export function toLocalIsoTimestamp(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  const offsetMin = -date.getTimezoneOffset()
  const sign = offsetMin >= 0 ? '+' : '-'
  const absOff = Math.abs(offsetMin)
  const offH = pad(Math.floor(absOff / 60))
  const offM = pad(absOff % 60)
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}${sign}${offH}:${offM}`
}

export function shiftIsoMinutes(baseIso: string, deltaMinutes: number): string {
  const parsed = new Date(baseIso)
  const baseMs = Number.isNaN(parsed.getTime()) ? Date.now() : parsed.getTime()
  return toLocalIsoTimestamp(new Date(baseMs + deltaMinutes * 60_000))
}
