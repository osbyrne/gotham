import { useCallback, useEffect, useState } from 'react'
import { SleepMonitor } from 'app-gothamnative'
import { ScrollView, ScrollViewContent, Text, View, useSafeAreaInsets } from 'nitro-ui-renderer'
import {
  type HealthSummary,
  type SleepPreferences,
  enqueueSleepSessions,
  flushOfflineQueues,
  loadPendingSleep,
  loadSleepPreferences,
  saveSleepPreferences,
} from '../api'
import { ActionButton, Card, Chip, ToggleRow, usePalette } from '../components/Ui'
import {
  type SleepScheduleEstimate,
  type SleepSessionRecord,
  formatBpm,
  formatClockWindow,
  formatDurationMinutes,
  formatRegularity,
  formatShortTimestamp,
} from '../sleepLogic'

interface SessionStatus {
  active: boolean
  micActive: boolean
  startedAt: string | null
  elapsedMinutes: number
  currentBpm: number | null
  regularity: number | null
  disturbanceCount: number
  pauseEventCount: number
}

function parseJson<T>(raw: string, fallback: T): T {
  if (!raw) return fallback
  try {
    return JSON.parse(raw) as T
  } catch {
    return fallback
  }
}

export function SleepScreen({
  summary,
  onSyncComplete,
}: {
  summary: HealthSummary | null
  onSyncComplete: () => void
}) {
  const palette = usePalette()
  const insets = useSafeAreaInsets()
  const [prefs, setPrefs] = useState<SleepPreferences>(() => loadSleepPreferences())
  const [status, setStatus] = useState<SessionStatus>(() =>
    parseJson(SleepMonitor.getSessionStatusJson(), {
      active: false,
      micActive: false,
      startedAt: null,
      elapsedMinutes: 0,
      currentBpm: null,
      regularity: null,
      disturbanceCount: 0,
      pauseEventCount: 0,
    }),
  )
  const [localSchedule, setLocalSchedule] = useState<SleepScheduleEstimate>(() =>
    parseJson(SleepMonitor.getEstimatedScheduleJson(), {
      sample_count: 0,
      typical_bedtime: null,
      typical_wake_time: null,
      avg_duration_minutes: null,
      avg_breathing_bpm: null,
    }),
  )
  const [pendingCount, setPendingCount] = useState(() => loadPendingSleep().length)
  const [notice, setNotice] = useState('')
  const [busy, setBusy] = useState(false)

  const refreshNative = useCallback(() => {
    const drained = parseJson<SleepSessionRecord[]>(
      SleepMonitor.drainCompletedSessionsJson(),
      [],
    )
    if (drained.length > 0) {
      enqueueSleepSessions(drained)
      flushOfflineQueues()
        .then(() => {
          setPendingCount(loadPendingSleep().length)
          onSyncComplete()
        })
        .catch(() => {})
    } else {
      setPendingCount(loadPendingSleep().length)
    }

    setStatus(
      parseJson(SleepMonitor.getSessionStatusJson(), {
        active: false,
        micActive: false,
        startedAt: null,
        elapsedMinutes: 0,
        currentBpm: null,
        regularity: null,
        disturbanceCount: 0,
        pauseEventCount: 0,
      }),
    )
    setLocalSchedule(
      parseJson(SleepMonitor.getEstimatedScheduleJson(), {
        sample_count: 0,
        typical_bedtime: null,
        typical_wake_time: null,
        avg_duration_minutes: null,
        avg_breathing_bpm: null,
      }),
    )
  }, [onSyncComplete])

  useEffect(() => {
    refreshNative()
    const timer = setInterval(refreshNative, 3000)
    return () => clearInterval(timer)
  }, [refreshNative])

  function updatePrefs(next: SleepPreferences) {
    setPrefs(next)
    saveSleepPreferences(next)
    SleepMonitor.setPassiveTrackingEnabled(next.passiveEnabled)
    SleepMonitor.configureArmedWindow(
      next.armedEnabled,
      next.armedStartHour,
      next.armedStartMinute,
      next.armedEndHour,
      next.armedEndMinute,
      next.listenBreathing,
    )
  }

  async function handleStartSession() {
    if (busy) return
    setBusy(true)
    setNotice('')
    try {
      if (prefs.listenBreathing) {
        if (!SleepMonitor.hasMicrophonePermission()) {
          const granted = await SleepMonitor.requestMicrophonePermission()
          if (!granted) {
            setNotice('Microphone permission is required for breathing listening.')
            return
          }
        }
        if (!SleepMonitor.hasNotificationPermission()) {
          await SleepMonitor.requestNotificationPermission()
        }
      }
      const started = await SleepMonitor.startSleepSession(
        prefs.listenBreathing,
        prefs.autoStopOnUnlock,
        10,
      )
      if (!started) {
        setNotice('Could not start sleep session. Check microphone permission.')
      }
      refreshNative()
    } finally {
      setBusy(false)
    }
  }

  async function handleStopSession() {
    if (busy) return
    setBusy(true)
    setNotice('')
    try {
      const raw = await SleepMonitor.stopSleepSession()
      if (raw) {
        const session = parseJson<SleepSessionRecord | null>(raw, null)
        if (session) enqueueSleepSessions([session])
      }
      const res = await flushOfflineQueues()
      setPendingCount(loadPendingSleep().length)
      if (res.lastError) {
        setNotice(`Saved locally; sync deferred (${res.lastError})`)
      } else {
        setNotice('Sleep session saved and synced to Gotham.')
      }
      onSyncComplete()
      refreshNative()
    } finally {
      setBusy(false)
    }
  }

  function handleToggleBreathing() {
    const nextListen = !prefs.listenBreathing
    if (nextListen && !SleepMonitor.hasMicrophonePermission()) {
      SleepMonitor.requestMicrophonePermission().catch(() => {})
    }
    updatePrefs({ ...prefs, listenBreathing: nextListen })
  }

  function handlePauseArmedWindow() {
    updatePrefs({ ...prefs, armedEnabled: false })
    setNotice('Bedtime window paused. Microphone stays completely off.')
  }

  const schedule =
    summary && summary.sleep_schedule.sample_count > 0
      ? summary.sleep_schedule
      : localSchedule

  const sessions = summary?.sleep_sessions ?? []
  const pendingSessions = loadPendingSleep()

  return (
    <ScrollView layout={{ flex: 1 }} style={{ background: palette.bg }}>
      <ScrollViewContent
        layout={{
          paddingTop: insets.top + 16,
          paddingBottom: insets.bottom + 24,
          paddingHorizontal: 16,
          gap: 14,
        }}
      >
        <Text fontSize={28} fontWeight="bold" color={palette.ink}>
          Sleep &amp; Breathing
        </Text>

        {/* Explicit live microphone banner */}
        <View
          layout={{
            padding: 14,
            borderWidth: 1,
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 10,
          }}
          style={{
            background: status.micActive ? palette.dangerBg : palette.card,
            borderColor: status.micActive ? palette.danger : palette.line,
            cornerRadius: 12,
          }}
        >
          <View layout={{ flex: 1, gap: 2 }}>
            <Text
              fontSize={14}
              fontWeight="semibold"
              color={status.micActive ? palette.danger : palette.ink}
            >
              {status.micActive
                ? 'Microphone ACTIVE - Listening for breathing'
                : status.active
                  ? 'Sleep session active - Microphone OFF'
                  : 'Microphone OFF'}
            </Text>
            <Text fontSize={12} color={palette.dim}>
              {status.micActive
                ? `${Math.round(status.elapsedMinutes)}m elapsed · ${formatBpm(status.currentBpm)} · Steady ${formatRegularity(status.regularity)} · On-device only`
                : status.active
                  ? `${Math.round(status.elapsedMinutes)}m elapsed · Timer mode`
                  : 'Mic never opens unless you start breathing listening or arm bedtime.'}
            </Text>
          </View>
          {status.active ? (
            <ActionButton
              label={status.micActive ? 'Stop Mic' : 'Stop'}
              variant={status.micActive ? 'danger' : 'primary'}
              onPress={handleStopSession}
              palette={palette}
            />
          ) : null}
        </View>

        {notice ? (
          <Text fontSize={13} color={palette.dim}>
            {notice}
          </Text>
        ) : null}

        {/* Estimated Sleep Schedule */}
        <Card palette={palette}>
          <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
            Estimated Sleep Schedule
          </Text>
          <View layout={{ flexDirection: 'row', justifyContent: 'space-between', gap: 12 }}>
            <View layout={{ flex: 1, gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Bedtime</Text>
              <Text fontSize={22} fontWeight="bold" color={palette.ink}>
                {schedule.typical_bedtime ?? '--:--'}
              </Text>
            </View>
            <View layout={{ flex: 1, gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Wake</Text>
              <Text fontSize={22} fontWeight="bold" color={palette.ink}>
                {schedule.typical_wake_time ?? '--:--'}
              </Text>
            </View>
            <View layout={{ flex: 1, gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Avg Sleep</Text>
              <Text fontSize={22} fontWeight="bold" color={palette.ink}>
                {formatDurationMinutes(schedule.avg_duration_minutes)}
              </Text>
            </View>
          </View>
          <Text fontSize={12} color={palette.dim}>
            {schedule.sample_count > 0
              ? `Based on ${schedule.sample_count} nights · Avg breathing ${formatBpm(schedule.avg_breathing_bpm)}`
              : 'Passive screen-off tracking learns your schedule without using the microphone.'}
          </Text>
        </Card>

        {/* Sleep Session Controls */}
        <Card palette={palette}>
          <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
            Sleep Session
          </Text>
          {!status.active ? (
            <ActionButton
              label={
                prefs.listenBreathing
                  ? 'Start Sleep + Breathing Mic'
                  : 'Start Sleep Timer (No Mic)'
              }
              variant="primary"
              onPress={handleStartSession}
              disabled={busy}
              palette={palette}
            />
          ) : (
            <ActionButton
              label="End Sleep Session"
              variant="danger"
              onPress={handleStopSession}
              disabled={busy}
              palette={palette}
            />
          )}

          <ToggleRow
            title="Listen for breathing patterns"
            subtitle="Off by default. Processes audio on-device only; never saved or uploaded."
            value={prefs.listenBreathing}
            onToggle={handleToggleBreathing}
            palette={palette}
          />
          <ToggleRow
            title="Auto-stop mic when phone unlocks"
            subtitle="Stops listening if you unlock your phone (after a 5 min start grace)."
            value={prefs.autoStopOnUnlock}
            onToggle={() =>
              updatePrefs({ ...prefs, autoStopOnUnlock: !prefs.autoStopOnUnlock })
            }
            palette={palette}
          />
          <ToggleRow
            title="Passive schedule estimation (no mic)"
            subtitle="Uses overnight screen-off intervals to estimate your sleep schedule."
            value={prefs.passiveEnabled}
            onToggle={() =>
              updatePrefs({ ...prefs, passiveEnabled: !prefs.passiveEnabled })
            }
            palette={palette}
          />
        </Card>

        {/* Armed Bedtime Window */}
        <Card palette={palette}>
          <View layout={{ flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' }}>
            <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
              Armed Bedtime Window
            </Text>
            <Text fontSize={13} color={palette.dim}>
              {formatClockWindow(
                prefs.armedStartHour,
                prefs.armedStartMinute,
                prefs.armedEndHour,
                prefs.armedEndMinute,
              )}
            </Text>
          </View>
          <ToggleRow
            title="Auto-listen when screen turns off in window"
            subtitle="Only active if breathing listening is also enabled above."
            value={prefs.armedEnabled}
            onToggle={() => updatePrefs({ ...prefs, armedEnabled: !prefs.armedEnabled })}
            palette={palette}
          />
          <View layout={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
            {[
              { label: '22:00 - 07:00', sh: 22, sm: 0, eh: 7, em: 0 },
              { label: '22:30 - 07:30', sh: 22, sm: 30, eh: 7, em: 30 },
              { label: '23:30 - 08:00', sh: 23, sm: 30, eh: 8, em: 0 },
            ].map((preset) => (
              <Chip
                key={preset.label}
                label={preset.label}
                selected={
                  prefs.armedStartHour === preset.sh &&
                  prefs.armedStartMinute === preset.sm &&
                  prefs.armedEndHour === preset.eh
                }
                onPress={() =>
                  updatePrefs({
                    ...prefs,
                    armedStartHour: preset.sh,
                    armedStartMinute: preset.sm,
                    armedEndHour: preset.eh,
                    armedEndMinute: preset.em,
                  })
                }
                palette={palette}
              />
            ))}
          </View>
          {prefs.armedEnabled ? (
            <ActionButton
              label="Not sleeping yet - Pause tonight"
              variant="secondary"
              onPress={handlePauseArmedWindow}
              palette={palette}
            />
          ) : null}
        </Card>

        {/* Recent Sleep Sessions */}
        <Card palette={palette}>
          <View layout={{ flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' }}>
            <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
              Recent Sessions
            </Text>
            {pendingCount > 0 ? (
              <Text fontSize={12} color={palette.dim}>
                {`${pendingCount} pending sync`}
              </Text>
            ) : null}
          </View>
          {pendingSessions.map((s) => (
            <View
              key={s.external_id}
              layout={{ paddingVertical: 8, borderWidth: 0, gap: 2 }}
            >
              <Text fontSize={14} fontWeight="medium" color={palette.ink}>
                {formatShortTimestamp(s.started_at)} ({formatDurationMinutes(s.duration_minutes)})
              </Text>
              <Text fontSize={12} color={palette.dim}>
                Queued offline · {s.mode} · {formatBpm(s.avg_breathing_bpm)}
              </Text>
            </View>
          ))}
          {sessions.length === 0 && pendingSessions.length === 0 ? (
            <Text fontSize={13} color={palette.dim}>
              No sleep sessions recorded yet.
            </Text>
          ) : (
            sessions.slice(0, 10).map((s) => (
              <View
                key={s.external_id}
                layout={{ paddingVertical: 8, gap: 2 }}
              >
                <View layout={{ flexDirection: 'row', justifyContent: 'space-between' }}>
                  <Text fontSize={14} fontWeight="medium" color={palette.ink}>
                    {formatShortTimestamp(s.started_at)}
                  </Text>
                  <Text fontSize={14} fontWeight="semibold" color={palette.ink}>
                    {formatDurationMinutes(s.duration_minutes)}
                  </Text>
                </View>
                <Text fontSize={12} color={palette.dim}>
                  {s.mode === 'audio_breathing'
                    ? `Breathing ${formatBpm(s.avg_breathing_bpm)} · Steady ${formatRegularity(s.breathing_regularity)} · ${s.pause_event_count ?? 0} pauses`
                    : s.mode === 'passive'
                      ? 'Passive screen-off estimate'
                      : 'Manual sleep timer'}
                </Text>
              </View>
            ))
          )}
        </Card>
      </ScrollViewContent>
    </ScrollView>
  )
}
