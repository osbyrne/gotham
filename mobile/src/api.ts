import { DeviceStore, MealCamera } from 'app-gothamnative'
import type { SleepScheduleEstimate, SleepSessionRecord } from './sleepLogic'

const KEY_SERVER_URL = 'server_url'
const KEY_MOBILE_KEY = 'mobile_key'
const KEY_PENDING_SLEEP = 'pending_sleep_queue'
const KEY_PENDING_MEALS = 'pending_meal_queue'
const KEY_PREFS = 'sleep_preferences'

export interface ServerConfig {
  serverUrl: string
  mobileKey: string
}

export interface SleepPreferences {
  listenBreathing: boolean
  autoStopOnUnlock: boolean
  passiveEnabled: boolean
  armedEnabled: boolean
  armedStartHour: number
  armedStartMinute: number
  armedEndHour: number
  armedEndMinute: number
}

export interface PendingMealUpload {
  external_id: string
  eaten_at: string
  note: string
  mime_type: string
  filePath: string
}

export interface MealFoodItem {
  name: string
  portion?: string
  calories_kcal?: number
  protein_g?: number
  carbs_g?: number
  fat_g?: number
  fiber_g?: number
}

export interface MealRecord {
  id: number
  external_id: string
  eaten_at: string
  mime_type: string
  note: string
  status: 'pending' | 'analyzed' | 'failed'
  provider?: string | null
  summary: string
  items: MealFoodItem[]
  calories_kcal?: number | null
  protein_g?: number | null
  carbs_g?: number | null
  fat_g?: number | null
  fiber_g?: number | null
  confidence?: string | null
  error?: string | null
}

export interface TodayNutritionTotals {
  day: string
  meal_count: number
  calories_kcal: number
  protein_g: number
  carbs_g: number
  fat_g: number
  fiber_g: number
}

export interface HealthSummary {
  day: string
  sleep_schedule: SleepScheduleEstimate
  sleep_sessions: SleepSessionRecord[]
  meals: MealRecord[]
  today_nutrition: TodayNutritionTotals
  vision_provider: string | null
}

export interface PingResult {
  ok: boolean
  server_unix: number
  vision_provider: string | null
}

export interface CalendarEntryRecord {
  id: number
  start_ts: number
  end_ts: number
  category: string
  title: string
  project: string | null
  notes: string
  source: string
  external_id: string | null
}

export interface BrowserSampleRecord {
  minute: number
  host: string
}

export interface ActiveFocusRecord {
  id: number
  title: string
  project: string
  started: number
}

export interface MobileCalendarPayload {
  entries: CalendarEntryRecord[]
  browser_samples: BrowserSampleRecord[]
  active_focus: ActiveFocusRecord | null
  history_entries: CalendarEntryRecord[]
  history_browser_minutes: number[]
  sleep_schedule: SleepScheduleEstimate
  sleep_sessions: SleepSessionRecord[]
  meals: MealRecord[]
}

const DEFAULT_PREFS: SleepPreferences = {
  listenBreathing: false,
  autoStopOnUnlock: true,
  passiveEnabled: true,
  armedEnabled: false,
  armedStartHour: 22,
  armedStartMinute: 30,
  armedEndHour: 7,
  armedEndMinute: 30,
}

export function loadServerConfig(): ServerConfig {
  return {
    serverUrl: DeviceStore.getString(KEY_SERVER_URL) || 'http://127.0.0.1:4781',
    mobileKey: DeviceStore.getString(KEY_MOBILE_KEY),
  }
}

export function saveServerConfig(cfg: ServerConfig): void {
  DeviceStore.setString(KEY_SERVER_URL, cfg.serverUrl.trim().replace(/\/+$/, ''))
  DeviceStore.setString(KEY_MOBILE_KEY, cfg.mobileKey.trim())
}

export function loadSleepPreferences(): SleepPreferences {
  const raw = DeviceStore.getString(KEY_PREFS)
  if (!raw) return DEFAULT_PREFS
  try {
    return { ...DEFAULT_PREFS, ...JSON.parse(raw) }
  } catch {
    return DEFAULT_PREFS
  }
}

export function saveSleepPreferences(prefs: SleepPreferences): void {
  DeviceStore.setString(KEY_PREFS, JSON.stringify(prefs))
}

export function loadPendingSleep(): SleepSessionRecord[] {
  const raw = DeviceStore.getString(KEY_PENDING_SLEEP)
  if (!raw) return []
  try {
    const parsed = JSON.parse(raw)
    return Array.isArray(parsed) ? parsed : []
  } catch {
    return []
  }
}

export function savePendingSleep(items: SleepSessionRecord[]): void {
  DeviceStore.setString(KEY_PENDING_SLEEP, JSON.stringify(items))
}

export function enqueueSleepSessions(sessions: SleepSessionRecord[]): SleepSessionRecord[] {
  if (sessions.length === 0) return loadPendingSleep()
  const current = loadPendingSleep()
  const byId = new Map<string, SleepSessionRecord>()
  for (const s of current) byId.set(s.external_id, s)
  for (const s of sessions) byId.set(s.external_id, s)
  const merged = Array.from(byId.values())
  savePendingSleep(merged)
  return merged
}

export function loadPendingMeals(): PendingMealUpload[] {
  const raw = DeviceStore.getString(KEY_PENDING_MEALS)
  if (!raw) return []
  try {
    const parsed = JSON.parse(raw)
    return Array.isArray(parsed) ? parsed : []
  } catch {
    return []
  }
}

export function savePendingMeals(items: PendingMealUpload[]): void {
  DeviceStore.setString(KEY_PENDING_MEALS, JSON.stringify(items))
}

export function enqueueMealUpload(item: PendingMealUpload): PendingMealUpload[] {
  const current = loadPendingMeals().filter((m) => m.external_id !== item.external_id)
  current.unshift(item)
  savePendingMeals(current)
  return current
}

function hasCredentials(cfg: ServerConfig): boolean {
  return Boolean(cfg.serverUrl.trim() && cfg.mobileKey.trim())
}

async function mobileFetch<T>(
  cfg: ServerConfig,
  path: string,
  init: { method?: 'GET' | 'POST' | 'PUT' | 'DELETE'; body?: unknown } = {},
): Promise<T> {
  if (!hasCredentials(cfg)) {
    throw new Error('Set server URL and mobile key first')
  }
  const url = `${cfg.serverUrl.trim().replace(/\/+$/, '')}${path}`
  const response = await fetch(url, {
    method: init.method ?? 'GET',
    headers: {
      Authorization: `Bearer ${cfg.mobileKey.trim()}`,
      'Content-Type': 'application/json',
    },
    body: init.body !== undefined ? JSON.stringify(init.body) : undefined,
  })
  if (!response.ok) {
    const msg = await response.text().catch(() => '')
    throw new Error(msg || `Gotham returned HTTP ${response.status}`)
  }
  return (await response.json()) as T
}

export async function pingGotham(cfg = loadServerConfig()): Promise<PingResult> {
  return mobileFetch<PingResult>(cfg, '/mobile/ping')
}

export async function fetchHealthSummary(cfg = loadServerConfig()): Promise<HealthSummary> {
  return mobileFetch<HealthSummary>(cfg, '/mobile/summary')
}

export async function fetchMobileCalendar(
  startSec: number,
  endSec: number,
  cfg = loadServerConfig(),
): Promise<MobileCalendarPayload> {
  const qs = `start=${Math.floor(startSec)}&end=${Math.floor(endSec)}`
  return mobileFetch<MobileCalendarPayload>(cfg, `/mobile/calendar?${qs}`)
}

export async function uploadSleepSession(
  session: SleepSessionRecord,
  cfg = loadServerConfig(),
): Promise<SleepSessionRecord> {
  const res = await mobileFetch<{ session: SleepSessionRecord }>(cfg, '/mobile/sleep', {
    method: 'POST',
    body: session,
  })
  return res.session
}

export async function uploadMealEntry(
  item: PendingMealUpload,
  cfg = loadServerConfig(),
): Promise<MealRecord> {
  const image_base64 = await MealCamera.readPhotoBase64(item.filePath)
  const res = await mobileFetch<{ meal: MealRecord }>(cfg, '/mobile/meals', {
    method: 'POST',
    body: {
      external_id: item.external_id,
      eaten_at: item.eaten_at,
      note: item.note,
      mime_type: item.mime_type,
      image_base64,
    },
  })
  return res.meal
}

export async function reanalyzeMealEntry(
  mealId: number,
  cfg = loadServerConfig(),
): Promise<MealRecord> {
  const res = await mobileFetch<{ meal: MealRecord }>(cfg, `/mobile/meals/${mealId}/reanalyze`, {
    method: 'POST',
    body: {},
  })
  return res.meal
}

export async function flushOfflineQueues(cfg = loadServerConfig()): Promise<{
  sleepSynced: number
  mealsSynced: number
  lastError: string | null
}> {
  if (!hasCredentials(cfg)) {
    return { sleepSynced: 0, mealsSynced: 0, lastError: null }
  }

  let sleepSynced = 0
  let mealsSynced = 0
  let lastError: string | null = null

  const pendingSleep = loadPendingSleep()
  const remainingSleep: SleepSessionRecord[] = []
  for (const s of pendingSleep) {
    try {
      await uploadSleepSession(s, cfg)
      sleepSynced += 1
    } catch (err) {
      lastError = err instanceof Error ? err.message : String(err)
      remainingSleep.push(s)
    }
  }
  savePendingSleep(remainingSleep)

  const pendingMeals = loadPendingMeals()
  const remainingMeals: PendingMealUpload[] = []
  for (const m of pendingMeals) {
    try {
      await uploadMealEntry(m, cfg)
      MealCamera.deleteLocalPhoto(m.filePath)
      mealsSynced += 1
    } catch (err) {
      lastError = err instanceof Error ? err.message : String(err)
      remainingMeals.push(m)
    }
  }
  savePendingMeals(remainingMeals)

  return { sleepSynced, mealsSynced, lastError }
}
