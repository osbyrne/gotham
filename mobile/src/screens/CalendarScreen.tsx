import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  ScrollView,
  ScrollViewContent,
  TapGestureRecognizer,
  Text,
  View,
  useColorScheme,
  useSafeAreaInsets,
} from 'nitro-ui-renderer'
import {
  type HealthSummary,
  type MobileCalendarPayload,
  fetchMobileCalendar,
  loadPendingMeals,
  loadPendingSleep,
} from '../api'
import {
  type CalendarEventBlock,
  type CalendarViewMode,
  type PatternKind,
  buildCalendarTimeline,
  formatDurationCompact,
  formatMinutesClock,
  formatTimeRange,
  getVisibleDays,
} from '../calendarLogic'
import { Card, Chip, usePalette } from '../components/Ui'

const HOUR_HEIGHT = 54
const GUTTER_WIDTH = 46
const HOURS = Array.from({ length: 24 }, (_, i) => i)

interface KindColors {
  label: string
  accent: string
  bg: string
  text: string
  subtext: string
  estBg: string
  estBorder: string
}

function getKindPalette(dark: boolean): Record<PatternKind, KindColors> {
  if (dark) {
    return {
      activity: {
        label: 'Activity',
        accent: '#8ab4f8',
        bg: '#1b2e4b',
        text: '#d2e3fc',
        subtext: '#9ec5fe',
        estBg: '#132033',
        estBorder: '#4c7cc9',
      },
      eating: {
        label: 'Eating',
        accent: '#ff8a65',
        bg: '#3f2217',
        text: '#ffccbc',
        subtext: '#ffab91',
        estBg: '#29160f',
        estBorder: '#b85c3d',
      },
      sleep: {
        label: 'Sleep',
        accent: '#9fa8da',
        bg: '#262447',
        text: '#e8eaf6',
        subtext: '#c5cae9',
        estBg: '#1a1933',
        estBorder: '#6972b5',
      },
    }
  }
  return {
    activity: {
      label: 'Activity',
      accent: '#1a73e8',
      bg: '#e8f0fe',
      text: '#174ea6',
      subtext: '#1967d2',
      estBg: '#f4f8ff',
      estBorder: '#8ab4f8',
    },
    eating: {
      label: 'Eating',
      accent: '#f4511e',
      bg: '#fef0e8',
      text: '#a52714',
      subtext: '#d84315',
      estBg: '#fff8f4',
      estBorder: '#f4a287',
    },
    sleep: {
      label: 'Sleep',
      accent: '#7986cb',
      bg: '#ede7f6',
      text: '#3949ab',
      subtext: '#5c6bc0',
      estBg: '#f7f4fc',
      estBorder: '#b39ddb',
    },
  }
}

function SmallButton({
  label,
  onPress,
  bg,
  borderColor,
  color,
}: {
  label: string
  onPress: () => void
  bg: string
  borderColor: string
  color: string
}) {
  const tap = useMemo(() => {
    const r = new TapGestureRecognizer()
    r.onTap = onPress
    return [r]
  }, [onPress])

  return (
    <View
      layout={{ paddingVertical: 6, paddingHorizontal: 10, borderWidth: 1, alignItems: 'center' }}
      style={{ background: bg, borderColor, cornerRadius: 8 }}
      gestureRecognizers={tap}
    >
      <Text fontSize={12} fontWeight="semibold" color={color} numberOfLines={1}>
        {label}
      </Text>
    </View>
  )
}

function FilterPill({
  label,
  dotColor,
  active,
  onPress,
  bg,
  borderColor,
  color,
}: {
  label: string
  dotColor: string
  active: boolean
  onPress: () => void
  bg: string
  borderColor: string
  color: string
}) {
  const tap = useMemo(() => {
    const r = new TapGestureRecognizer()
    r.onTap = onPress
    return [r]
  }, [onPress])

  return (
    <View
      layout={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: 6,
        paddingVertical: 5,
        paddingHorizontal: 10,
        borderWidth: 1,
      }}
      style={{
        background: bg,
        borderColor: active ? dotColor : borderColor,
        cornerRadius: 999,
        opacity: active ? 1 : 0.45,
      }}
      gestureRecognizers={tap}
    >
      <View
        layout={{ width: 8, height: 8 }}
        style={{ background: dotColor, cornerRadius: 4 }}
      />
      <Text fontSize={12} fontWeight={active ? 'semibold' : 'regular'} color={color} numberOfLines={1}>
        {label}
      </Text>
    </View>
  )
}

function DayHeaderCell({
  weekday,
  dayNumber,
  isToday,
  todayAccent,
  ink,
  dim,
  onPress,
}: {
  weekday: string
  dayNumber: number
  isToday: boolean
  todayAccent: string
  ink: string
  dim: string
  onPress: () => void
}) {
  const tap = useMemo(() => {
    const r = new TapGestureRecognizer()
    r.onTap = onPress
    return [r]
  }, [onPress])

  return (
    <View
      layout={{ flex: 1, alignItems: 'center', paddingVertical: 6, gap: 3 }}
      gestureRecognizers={tap}
    >
      <Text
        fontSize={10}
        fontWeight="semibold"
        color={isToday ? todayAccent : dim}
        numberOfLines={1}
      >
        {weekday.toUpperCase()}
      </Text>
      <View
        layout={{ width: 26, height: 26, alignItems: 'center', justifyContent: 'center' }}
        style={{
          background: isToday ? todayAccent : 'transparent',
          cornerRadius: 13,
        }}
      >
        <Text
          fontSize={13}
          fontWeight={isToday ? 'bold' : 'medium'}
          color={isToday ? '#ffffff' : ink}
          numberOfLines={1}
        >
          {String(dayNumber)}
        </Text>
      </View>
    </View>
  )
}

function EventBlockView({
  event,
  dayStartSec,
  colors,
  compact,
  selected,
  onSelect,
}: {
  event: CalendarEventBlock
  dayStartSec: number
  colors: KindColors
  compact: boolean
  selected: boolean
  onSelect: (ev: CalendarEventBlock) => void
}) {
  const tap = useMemo(() => {
    const r = new TapGestureRecognizer()
    r.onTap = () => onSelect(event)
    return [r]
  }, [event, onSelect])

  const top = ((event.startSec - dayStartSec) / 3600) * HOUR_HEIGHT
  const rawHeight = ((event.endSec - event.startSec) / 3600) * HOUR_HEIGHT
  const height = Math.max(18, rawHeight)
  const widthPct = 100 / Math.max(1, event.laneCount)
  const leftPct = event.lane * widthPct

  const showSubtitle = !compact && height >= 36 && Boolean(event.subtitle)

  return (
    <View
      layout={{
        position: 'absolute',
        top,
        left: `${leftPct}%`,
        width: `${widthPct}%`,
        height,
        paddingHorizontal: 1,
        paddingVertical: 1,
      }}
      gestureRecognizers={tap}
    >
      <View
        layout={{
          flex: 1,
          flexDirection: 'row',
          overflow: 'hidden',
          borderWidth: event.estimated || selected ? 1 : 0,
        }}
        style={{
          background: event.estimated ? colors.estBg : colors.bg,
          borderColor: selected ? colors.accent : event.estimated ? colors.estBorder : 'transparent',
          cornerRadius: 5,
        }}
      >
        <View
          layout={{ width: compact ? 2 : 3 }}
          style={{
            background: colors.accent,
            opacity: event.estimated ? 0.55 : 1,
          }}
        />
        <View
          layout={{
            flex: 1,
            paddingHorizontal: compact ? 3 : 5,
            paddingVertical: 2,
            gap: 1,
            overflow: 'hidden',
          }}
        >
          <Text
            fontSize={compact ? 9 : 11}
            fontWeight="semibold"
            color={colors.text}
            numberOfLines={1}
          >
            {event.title}
          </Text>
          {showSubtitle ? (
            <Text fontSize={10} color={colors.subtext} numberOfLines={1}>
              {event.subtitle}
            </Text>
          ) : null}
        </View>
      </View>
    </View>
  )
}

export function CalendarScreen({
  summary,
  onSyncComplete,
}: {
  summary: HealthSummary | null
  onSyncComplete: () => void
}) {
  const palette = usePalette()
  const scheme = useColorScheme()
  const dark = scheme === 'dark'
  const insets = useSafeAreaInsets()
  const kindColors = useMemo(() => getKindPalette(dark), [dark])

  const [mode, setMode] = useState<CalendarViewMode>('three_day')
  const [anchorOffset, setAnchorOffset] = useState(0)
  const [showEstimated, setShowEstimated] = useState(true)
  const [visibleKinds, setVisibleKinds] = useState<Record<PatternKind, boolean>>({
    activity: true,
    eating: true,
    sleep: true,
  })
  const [payload, setPayload] = useState<MobileCalendarPayload | null>(null)
  const [loading, setLoading] = useState(false)
  const [offlineNote, setOfflineNote] = useState('')
  const [selectedEvent, setSelectedEvent] = useState<CalendarEventBlock | null>(null)
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000))

  useEffect(() => {
    const timer = setInterval(() => {
      setNowSec(Math.floor(Date.now() / 1000))
    }, 60_000)
    return () => clearInterval(timer)
  }, [])

  const visibleRange = useMemo(
    () => getVisibleDays(mode, anchorOffset, nowSec),
    [mode, anchorOffset, nowSec],
  )
  const rangeStartSec = visibleRange.days[0].startSec
  const rangeEndSec = visibleRange.days[visibleRange.days.length - 1].endSec

  const loadCalendar = useCallback(async () => {
    setLoading(true)
    setOfflineNote('')
    try {
      const data = await fetchMobileCalendar(rangeStartSec, rangeEndSec)
      setPayload(data)
    } catch {
      setOfflineNote('Showing local & estimated data (server offline or unpaired)')
    } finally {
      setLoading(false)
    }
  }, [rangeStartSec, rangeEndSec])

  useEffect(() => {
    loadCalendar()
  }, [loadCalendar])

  const timeline = useMemo(() => {
    return buildCalendarTimeline({
      mode,
      anchorOffsetDays: anchorOffset,
      nowSec,
      showEstimated,
      payload,
      fallbackSleepSessions: summary?.sleep_sessions ?? [],
      fallbackSleepSchedule: summary?.sleep_schedule ?? null,
      fallbackMeals: summary?.meals ?? [],
      pendingSleep: loadPendingSleep(),
      pendingMeals: loadPendingMeals(),
    })
  }, [mode, anchorOffset, nowSec, showEstimated, payload, summary])

  function stepRange(direction: -1 | 1) {
    const delta = mode === 'day' ? 1 : mode === 'three_day' ? 3 : 7
    setAnchorOffset((prev) => prev + direction * delta)
    setSelectedEvent(null)
  }

  function jumpToDate(targetDate: Date) {
    const today = new Date(nowSec * 1000)
    today.setHours(0, 0, 0, 0)
    const target = new Date(targetDate)
    target.setHours(0, 0, 0, 0)
    const diffDays = Math.round((target.getTime() - today.getTime()) / 86_400_000)
    setAnchorOffset(diffDays)
    setMode('day')
    setSelectedEvent(null)
  }

  function toggleKind(kind: PatternKind) {
    setVisibleKinds((prev) => ({ ...prev, [kind]: !prev[kind] }))
  }

  const googleBlue = dark ? '#8ab4f8' : '#1a73e8'
  const nowLineColor = '#ea4335'
  const compactBlocks = mode === 'week'

  return (
    <View layout={{ flex: 1, paddingTop: insets.top }} style={{ background: palette.bg }}>
      {/* Top Google Calendar style toolbar */}
      <View
        layout={{
          paddingHorizontal: 14,
          paddingTop: 10,
          paddingBottom: 10,
          gap: 10,
          borderWidth: 1,
        }}
        style={{
          background: palette.card,
          borderColor: palette.line,
        }}
      >
        <View
          layout={{
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 8,
          }}
        >
          <View layout={{ flex: 1, gap: 2 }}>
            <Text fontSize={20} fontWeight="bold" color={palette.ink} numberOfLines={1}>
              {timeline.rangeLabel}
            </Text>
            <Text fontSize={11} color={palette.dim} numberOfLines={1}>
              {offlineNote ||
                (loading
                  ? 'Syncing calendar…'
                  : `Activity ${formatDurationCompact(timeline.totalsByKind.activity)} · Sleep ${formatDurationCompact(timeline.totalsByKind.sleep)}`)}
            </Text>
          </View>
          <View layout={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
            <SmallButton
              label="<"
              onPress={() => stepRange(-1)}
              bg={palette.subtleBg}
              borderColor={palette.line}
              color={palette.ink}
            />
            <SmallButton
              label="Today"
              onPress={() => {
                setAnchorOffset(0)
                setSelectedEvent(null)
              }}
              bg={anchorOffset === 0 ? googleBlue : palette.subtleBg}
              borderColor={anchorOffset === 0 ? googleBlue : palette.line}
              color={anchorOffset === 0 ? '#ffffff' : palette.ink}
            />
            <SmallButton
              label=">"
              onPress={() => stepRange(1)}
              bg={palette.subtleBg}
              borderColor={palette.line}
              color={palette.ink}
            />
            <SmallButton
              label={loading ? '…' : 'Sync'}
              onPress={() => {
                onSyncComplete()
                loadCalendar()
              }}
              bg={palette.subtleBg}
              borderColor={palette.line}
              color={palette.ink}
            />
          </View>
        </View>

        {/* View mode switcher */}
        <View layout={{ flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
          <Chip
            label="Day"
            selected={mode === 'day'}
            onPress={() => setMode('day')}
            palette={palette}
          />
          <Chip
            label="3 Day"
            selected={mode === 'three_day'}
            onPress={() => setMode('three_day')}
            palette={palette}
          />
          <Chip
            label="Week"
            selected={mode === 'week'}
            onPress={() => setMode('week')}
            palette={palette}
          />
          <Chip
            label={showEstimated ? 'Est. ON' : 'Est. OFF'}
            selected={showEstimated}
            onPress={() => setShowEstimated((v) => !v)}
            palette={palette}
          />
        </View>

        {/* Color-coded legend / filters */}
        <View layout={{ flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
          {(['activity', 'eating', 'sleep'] as PatternKind[]).map((kind) => (
            <FilterPill
              key={kind}
              label={kindColors[kind].label}
              dotColor={kindColors[kind].accent}
              active={visibleKinds[kind]}
              onPress={() => toggleKind(kind)}
              bg={palette.subtleBg}
              borderColor={palette.line}
              color={palette.ink}
            />
          ))}
        </View>
      </View>

      {/* Sticky day-of-week header row */}
      <View
        layout={{
          flexDirection: 'row',
          alignItems: 'center',
          borderWidth: 1,
          paddingRight: 6,
        }}
        style={{ background: palette.card, borderColor: palette.line }}
      >
        <View layout={{ width: GUTTER_WIDTH, alignItems: 'center', justifyContent: 'center' }}>
          <Text fontSize={10} color={palette.dim}>
            24h
          </Text>
        </View>
        <View layout={{ flex: 1, flexDirection: 'row' }}>
          {timeline.days.map((day) => (
            <DayHeaderCell
              key={day.isoDate}
              weekday={day.weekdayShort}
              dayNumber={day.dayNumber}
              isToday={day.isToday}
              todayAccent={googleBlue}
              ink={palette.ink}
              dim={palette.dim}
              onPress={() => jumpToDate(day.date)}
            />
          ))}
        </View>
      </View>

      {/* Selected event detail banner */}
      {selectedEvent ? (
        <View
          layout={{
            paddingHorizontal: 14,
            paddingVertical: 10,
            borderWidth: 1,
            gap: 4,
          }}
          style={{
            background: kindColors[selectedEvent.kind].bg,
            borderColor: kindColors[selectedEvent.kind].accent,
          }}
        >
          <View
            layout={{
              flexDirection: 'row',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 8,
            }}
          >
            <View layout={{ flex: 1, gap: 2 }}>
              <Text
                fontSize={14}
                fontWeight="bold"
                color={kindColors[selectedEvent.kind].text}
                numberOfLines={1}
              >
                {selectedEvent.title}
              </Text>
              <Text fontSize={12} color={kindColors[selectedEvent.kind].subtext}>
                {formatTimeRange(selectedEvent.startSec, selectedEvent.endSec)} ·{' '}
                {formatDurationCompact(selectedEvent.endSec - selectedEvent.startSec)} ·{' '}
                {selectedEvent.estimated ? 'Estimated' : selectedEvent.sourceLabel}
              </Text>
            </View>
            <SmallButton
              label="Close"
              onPress={() => setSelectedEvent(null)}
              bg={palette.card}
              borderColor={kindColors[selectedEvent.kind].accent}
              color={palette.ink}
            />
          </View>
          {selectedEvent.details.map((line, i) => (
            <Text key={i} fontSize={12} color={kindColors[selectedEvent.kind].text}>
              {line}
            </Text>
          ))}
        </View>
      ) : null}

      {/* Scrollable 24-hour Google Calendar grid + learned patterns card */}
      <ScrollView layout={{ flex: 1 }} contentInsetAdjustmentBehavior="never">
        <ScrollViewContent layout={{ paddingBottom: insets.bottom + 24 }}>
          <View
            layout={{
              flexDirection: 'row',
              height: 24 * HOUR_HEIGHT,
              paddingRight: 6,
            }}
            style={{ background: palette.card }}
          >
            {/* Left hour gutter */}
            <View layout={{ width: GUTTER_WIDTH, height: 24 * HOUR_HEIGHT }}>
              {HOURS.map((hour) => (
                <View
                  key={hour}
                  layout={{
                    position: 'absolute',
                    top: hour * HOUR_HEIGHT - 6,
                    left: 0,
                    right: 6,
                    alignItems: 'flex-end',
                  }}
                >
                  {hour > 0 ? (
                    <Text fontSize={10} color={palette.dim} numberOfLines={1}>
                      {`${String(hour).padStart(2, '0')}:00`}
                    </Text>
                  ) : null}
                </View>
              ))}
            </View>

            {/* Day columns */}
            <View layout={{ flex: 1, flexDirection: 'row', height: 24 * HOUR_HEIGHT }}>
              {timeline.days.map((day, colIdx) => {
                const filteredEvents = day.events.filter((ev) => visibleKinds[ev.kind])
                const showNow = nowSec >= day.dayStartSec && nowSec < day.dayEndSec
                const nowTop = ((nowSec - day.dayStartSec) / 3600) * HOUR_HEIGHT

                return (
                  <View
                    key={day.isoDate}
                    layout={{
                      flex: 1,
                      height: 24 * HOUR_HEIGHT,
                      position: 'relative',
                    }}
                  >
                    {/* Left column divider */}
                    {colIdx > 0 ? (
                      <View
                        layout={{ position: 'absolute', top: 0, bottom: 0, left: 0, width: 1 }}
                        style={{ background: palette.line }}
                      />
                    ) : null}

                    {/* Hour gridlines */}
                    {HOURS.map((hour) => (
                      <View
                        key={hour}
                        layout={{
                          position: 'absolute',
                          top: hour * HOUR_HEIGHT,
                          left: 0,
                          right: 0,
                          height: 1,
                        }}
                        style={{ background: palette.line, opacity: hour === 0 ? 0 : 0.7 }}
                      />
                    ))}

                    {/* Event blocks */}
                    {filteredEvents.map((ev) => (
                      <EventBlockView
                        key={ev.id}
                        event={ev}
                        dayStartSec={day.dayStartSec}
                        colors={kindColors[ev.kind]}
                        compact={compactBlocks}
                        selected={selectedEvent?.id === ev.id}
                        onSelect={setSelectedEvent}
                      />
                    ))}

                    {/* Google Calendar red "now" indicator */}
                    {showNow ? (
                      <View
                        layout={{
                          position: 'absolute',
                          top: nowTop - 4,
                          left: 0,
                          right: 0,
                          height: 8,
                          flexDirection: 'row',
                          alignItems: 'center',
                        }}
                      >
                        <View
                          layout={{ width: 8, height: 8, marginLeft: -4 }}
                          style={{ background: nowLineColor, cornerRadius: 4 }}
                        />
                        <View
                          layout={{ flex: 1, height: 2 }}
                          style={{ background: nowLineColor }}
                        />
                      </View>
                    ) : null}
                  </View>
                )
              })}
            </View>
          </View>

          {/* Learned patterns summary card */}
          <View layout={{ padding: 14 }}>
            <Card palette={palette}>
              <Text fontSize={15} fontWeight="bold" color={palette.ink}>
                Estimated Patterns from Recorded Data
              </Text>
              <Text fontSize={12} color={palette.dim}>
                Solid blocks show recorded logs; outlined blocks show estimated windows derived from your history.
              </Text>

              <View layout={{ gap: 6, marginTop: 4 }}>
                <Text fontSize={13} fontWeight="semibold" color={kindColors.sleep.accent}>
                  Sleep:{' '}
                  {timeline.patternSummary.sleepWindow
                    ? `${timeline.patternSummary.sleepWindow} (${formatDurationCompact((timeline.patternSummary.sleepAvgMinutes ?? 0) * 60)} avg · ${timeline.patternSummary.sleepSampleCount} night(s))`
                    : 'Record sleep sessions to estimate your schedule'}
                </Text>

                <Text fontSize={13} fontWeight="semibold" color={kindColors.eating.accent}>
                  Eating:{' '}
                  {timeline.patternSummary.mealWindows.length > 0
                    ? timeline.patternSummary.mealWindows
                        .map(
                          (m) =>
                            `${m.label} ~${m.time}${m.avgCalories != null ? ` (${m.avgCalories} kcal)` : ''}`,
                        )
                        .join(' · ')
                    : 'Log meals to estimate your eating windows'}
                </Text>

                <Text fontSize={13} fontWeight="semibold" color={kindColors.activity.accent}>
                  Activity:{' '}
                  {timeline.patternSummary.activeWindows.length > 0
                    ? timeline.patternSummary.activeWindows
                        .map(
                          (a) =>
                            `${formatMinutesClock(a.startMinute)}-${formatMinutesClock(a.endMinute)}`,
                        )
                        .join(' · ')
                    : 'Record focus or browser activity to estimate active hours'}
                </Text>
              </View>
            </Card>
          </View>
        </ScrollViewContent>
      </ScrollView>
    </View>
  )
}
