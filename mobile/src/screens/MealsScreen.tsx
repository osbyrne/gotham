import { useMemo, useState } from 'react'
import { MealCamera } from 'app-gothamnative'
import {
  Image,
  ScrollView,
  ScrollViewContent,
  Text,
  TextInput,
  View,
  useSafeAreaInsets,
} from 'nitro-ui-renderer'
import { ImageLoader } from 'nitro-ui-renderer/hybrids'
import {
  type HealthSummary,
  type PendingMealUpload,
  enqueueMealUpload,
  flushOfflineQueues,
  loadPendingMeals,
  reanalyzeMealEntry,
} from '../api'
import { ActionButton, Card, Chip, usePalette } from '../components/Ui'
import {
  formatShortTimestamp,
  shiftIsoMinutes,
  toLocalIsoTimestamp,
} from '../sleepLogic'

interface DraftMeal {
  external_id: string
  filePath: string
  mimeType: string
  eatenAt: string
  note: string
}

interface CaptureResult {
  cancelled: boolean
  filePath?: string
  mimeType?: string
  capturedAt?: string
  error?: string
}

export function MealsScreen({
  summary,
  onSyncComplete,
}: {
  summary: HealthSummary | null
  onSyncComplete: () => void
}) {
  const palette = usePalette()
  const insets = useSafeAreaInsets()
  const [draft, setDraft] = useState<DraftMeal | null>(null)
  const [noteKey, setNoteKey] = useState(0)
  const [pendingMeals, setPendingMeals] = useState<PendingMealUpload[]>(() =>
    loadPendingMeals(),
  )
  const [statusMsg, setStatusMsg] = useState('')
  const [busy, setBusy] = useState(false)

  const previewLoader = useMemo(() => {
    if (!draft) return null
    const path = draft.filePath
    return new ImageLoader(() => MealCamera.readPhotoBytes(path))
  }, [draft?.filePath])

  async function handleCapture(mode: 'camera' | 'library') {
    if (busy) return
    setBusy(true)
    setStatusMsg('')
    try {
      const raw =
        mode === 'camera'
          ? await MealCamera.captureMealPhoto()
          : await MealCamera.pickMealPhoto()
      const res = JSON.parse(raw) as CaptureResult
      if (res.cancelled || !res.filePath) {
        if (res.error) setStatusMsg(res.error)
        return
      }
      if (draft) {
        MealCamera.deleteLocalPhoto(draft.filePath)
      }
      setDraft({
        external_id: `meal-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        filePath: res.filePath,
        mimeType: res.mimeType || 'image/jpeg',
        eatenAt: res.capturedAt || toLocalIsoTimestamp(new Date()),
        note: '',
      })
      setNoteKey((k) => k + 1)
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  function handleDiscardDraft() {
    if (!draft) return
    MealCamera.deleteLocalPhoto(draft.filePath)
    setDraft(null)
  }

  async function handleSendDraft() {
    if (!draft || busy) return
    setBusy(true)
    setStatusMsg('')
    try {
      enqueueMealUpload({
        external_id: draft.external_id,
        eaten_at: draft.eatenAt,
        note: draft.note.trim(),
        mime_type: draft.mimeType,
        filePath: draft.filePath,
      })
      setDraft(null)
      const res = await flushOfflineQueues()
      setPendingMeals(loadPendingMeals())
      if (res.lastError) {
        setStatusMsg(`Queued offline (${res.lastError})`)
      } else {
        setStatusMsg('Meal sent to Gotham for nutrition estimation.')
      }
      onSyncComplete()
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleReanalyze(mealId: number) {
    if (busy) return
    setBusy(true)
    setStatusMsg('')
    try {
      await reanalyzeMealEntry(mealId)
      setStatusMsg('Re-analysis requested.')
      onSyncComplete()
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  const today = summary?.today_nutrition
  const meals = summary?.meals ?? []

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
          Meals &amp; Nutrition
        </Text>

        <View layout={{ flexDirection: 'row', gap: 10 }}>
          <ActionButton
            label="Take Meal Photo"
            variant="primary"
            flex={1}
            onPress={() => handleCapture('camera')}
            disabled={busy}
            palette={palette}
          />
          <ActionButton
            label="Pick Photo"
            variant="secondary"
            flex={1}
            onPress={() => handleCapture('library')}
            disabled={busy}
            palette={palette}
          />
        </View>

        {statusMsg ? (
          <Text fontSize={13} color={palette.dim}>
            {statusMsg}
          </Text>
        ) : null}

        {draft ? (
          <Card palette={palette}>
            <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
              Log Meal Photo
            </Text>
            {previewLoader ? (
              <Image
                image={previewLoader}
                resizeMode="cover"
                layout={{ width: '100%', height: 220 }}
                style={{ cornerRadius: 10 }}
              />
            ) : null}
            <Text fontSize={13} fontWeight="medium" color={palette.ink}>
              Eaten at: {formatShortTimestamp(draft.eatenAt)}
            </Text>
            <View layout={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
              <Chip
                label="Now"
                onPress={() =>
                  setDraft({ ...draft, eatenAt: toLocalIsoTimestamp(new Date()) })
                }
                palette={palette}
              />
              <Chip
                label="-15m"
                onPress={() =>
                  setDraft({ ...draft, eatenAt: shiftIsoMinutes(draft.eatenAt, -15) })
                }
                palette={palette}
              />
              <Chip
                label="-30m"
                onPress={() =>
                  setDraft({ ...draft, eatenAt: shiftIsoMinutes(draft.eatenAt, -30) })
                }
                palette={palette}
              />
              <Chip
                label="-1h"
                onPress={() =>
                  setDraft({ ...draft, eatenAt: shiftIsoMinutes(draft.eatenAt, -60) })
                }
                palette={palette}
              />
            </View>
            <TextInput
              key={noteKey}
              defaultValue={draft.note}
              placeholder="Optional note (e.g. lunch, 2 eggs and toast)"
              onTextChanged={(c) => setDraft((prev) => (prev ? { ...prev, note: c.text } : null))}
              layout={{ padding: 12, borderWidth: 1 }}
              style={{
                background: palette.subtleBg,
                borderColor: palette.line,
                cornerRadius: 10,
              }}
            />
            <View layout={{ flexDirection: 'row', gap: 10 }}>
              <ActionButton
                label="Discard"
                variant="secondary"
                flex={1}
                onPress={handleDiscardDraft}
                palette={palette}
              />
              <ActionButton
                label="Send to Gotham"
                variant="primary"
                flex={2}
                onPress={handleSendDraft}
                disabled={busy}
                palette={palette}
              />
            </View>
          </Card>
        ) : null}

        <Card palette={palette}>
          <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
            Today&apos;s Nutrition
          </Text>
          <View layout={{ flexDirection: 'row', justifyContent: 'space-between', gap: 8 }}>
            <View layout={{ gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Calories</Text>
              <Text fontSize={22} fontWeight="bold" color={palette.ink}>
                {String(today?.calories_kcal ?? 0)} kcal
              </Text>
            </View>
            <View layout={{ gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Protein</Text>
              <Text fontSize={18} fontWeight="semibold" color={palette.ink}>
                {String(today?.protein_g ?? 0)}g
              </Text>
            </View>
            <View layout={{ gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Carbs</Text>
              <Text fontSize={18} fontWeight="semibold" color={palette.ink}>
                {String(today?.carbs_g ?? 0)}g
              </Text>
            </View>
            <View layout={{ gap: 2 }}>
              <Text fontSize={12} color={palette.dim}>Fat</Text>
              <Text fontSize={18} fontWeight="semibold" color={palette.ink}>
                {String(today?.fat_g ?? 0)}g
              </Text>
            </View>
          </View>
          <Text fontSize={12} color={palette.dim}>
            {`${today?.meal_count ?? 0} logged meals today${summary?.vision_provider ? ` · Analyzer: ${summary.vision_provider}` : ' · Configure a vision key on Gotham server to auto-estimate macros'}`}
          </Text>
        </Card>

        {pendingMeals.length > 0 ? (
          <Card palette={palette}>
            <Text fontSize={15} fontWeight="semibold" color={palette.ink}>
              {`Queued Offline (${pendingMeals.length})`}
            </Text>
            {pendingMeals.map((m) => (
              <View key={m.external_id} layout={{ paddingVertical: 4 }}>
                <Text fontSize={14} color={palette.ink}>
                  {formatShortTimestamp(m.eaten_at)} {m.note ? `· ${m.note}` : ''}
                </Text>
                <Text fontSize={12} color={palette.dim}>
                  Waiting for Gotham server connection
                </Text>
              </View>
            ))}
          </Card>
        ) : null}

        <Card palette={palette}>
          <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
            Recent Meals
          </Text>
          {meals.length === 0 ? (
            <Text fontSize={13} color={palette.dim}>
              No meals logged on the Gotham server yet.
            </Text>
          ) : (
            meals.slice(0, 20).map((m) => (
              <View key={String(m.id)} layout={{ paddingVertical: 8, gap: 4 }}>
                <View layout={{ flexDirection: 'row', justifyContent: 'space-between', gap: 8 }}>
                  <Text fontSize={15} fontWeight="semibold" color={palette.ink} layout={{ flex: 1 }}>
                    {m.summary || m.note || 'Meal photo'}
                  </Text>
                  <Text fontSize={13} fontWeight="semibold" color={palette.ink}>
                    {m.calories_kcal != null ? `${m.calories_kcal} kcal` : m.status}
                  </Text>
                </View>
                <Text fontSize={12} color={palette.dim}>
                  {formatShortTimestamp(m.eaten_at)}
                  {m.protein_g != null
                    ? ` · P ${m.protein_g}g · C ${m.carbs_g ?? 0}g · F ${m.fat_g ?? 0}g`
                    : ''}
                </Text>
                {m.status !== 'analyzed' ? (
                  <View layout={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                    <ActionButton
                      label={m.status === 'failed' ? 'Retry analysis' : 'Analyze now'}
                      onPress={() => handleReanalyze(m.id)}
                      palette={palette}
                    />
                  </View>
                ) : null}
              </View>
            ))
          )}
        </Card>
      </ScrollViewContent>
    </ScrollView>
  )
}
