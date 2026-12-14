import { useState } from 'react'
import {
  ScrollView,
  ScrollViewContent,
  Text,
  TextInput,
  View,
  useSafeAreaInsets,
} from 'nitro-ui-renderer'
import {
  flushOfflineQueues,
  loadPendingMeals,
  loadPendingSleep,
  loadServerConfig,
  pingGotham,
  saveServerConfig,
} from '../api'
import { ActionButton, Card, Chip, usePalette } from '../components/Ui'

export function SettingsScreen({
  onSyncComplete,
}: {
  onSyncComplete: () => void
}) {
  const palette = usePalette()
  const insets = useSafeAreaInsets()
  const initial = loadServerConfig()
  const [serverUrl, setServerUrl] = useState(initial.serverUrl)
  const [mobileKey, setMobileKey] = useState(initial.mobileKey)
  const [inputKey, setInputKey] = useState(0)
  const [status, setStatus] = useState('')
  const [busy, setBusy] = useState(false)

  function handleSave() {
    saveServerConfig({ serverUrl, mobileKey })
    setStatus('Saved server settings.')
  }

  async function handleTest() {
    if (busy) return
    setBusy(true)
    setStatus('Connecting to Gotham...')
    try {
      const cfg = { serverUrl: serverUrl.trim(), mobileKey: mobileKey.trim() }
      saveServerConfig(cfg)
      const res = await pingGotham(cfg)
      setStatus(
        `Connected! Vision analyzer: ${res.vision_provider ?? 'not configured (photos queue as pending)'}`,
      )
      onSyncComplete()
    } catch (err) {
      setStatus(`Connection failed: ${err instanceof Error ? err.message : String(err)}`)
    } finally {
      setBusy(false)
    }
  }

  async function handleSyncNow() {
    if (busy) return
    setBusy(true)
    try {
      const cfg = { serverUrl: serverUrl.trim(), mobileKey: mobileKey.trim() }
      saveServerConfig(cfg)
      const res = await flushOfflineQueues(cfg)
      if (res.lastError) {
        setStatus(`Synced ${res.sleepSynced} sleep, ${res.mealsSynced} meals. Error: ${res.lastError}`)
      } else {
        setStatus(`Synced ${res.sleepSynced} sleep sessions and ${res.mealsSynced} meals.`)
      }
      onSyncComplete()
    } finally {
      setBusy(false)
    }
  }

  const pendingTotal = loadPendingSleep().length + loadPendingMeals().length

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
          Gotham Server
        </Text>

        <Card palette={palette}>
          <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
            Connection
          </Text>
          <Text fontSize={12} color={palette.dim}>
            Server URL (use 127.0.0.1:4781 with adb reverse, or 10.0.2.2:4781 in the Android emulator)
          </Text>
          <TextInput
            key={`url-${inputKey}`}
            defaultValue={serverUrl}
            placeholder="http://127.0.0.1:4781"
            onTextChanged={(c) => setServerUrl(c.text)}
            layout={{ padding: 12, borderWidth: 1 }}
            style={{
              background: palette.subtleBg,
              borderColor: palette.line,
              cornerRadius: 10,
            }}
          />
          <View layout={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
            <Chip
              label="adb reverse (127.0.0.1:4781)"
              selected={serverUrl === 'http://127.0.0.1:4781'}
              onPress={() => {
                setServerUrl('http://127.0.0.1:4781')
                setInputKey((k) => k + 1)
              }}
              palette={palette}
            />
            <Chip
              label="Emulator (10.0.2.2:4781)"
              selected={serverUrl === 'http://10.0.2.2:4781'}
              onPress={() => {
                setServerUrl('http://10.0.2.2:4781')
                setInputKey((k) => k + 1)
              }}
              palette={palette}
            />
          </View>

          <Text fontSize={12} color={palette.dim}>
            Mobile pairing key (from ~/.gotham/mobile.key or Health tab in Gotham)
          </Text>
          <TextInput
            key={`key-${inputKey}`}
            defaultValue={mobileKey}
            placeholder="Paste UUID key"
            onTextChanged={(c) => setMobileKey(c.text)}
            layout={{ padding: 12, borderWidth: 1 }}
            style={{
              background: palette.subtleBg,
              borderColor: palette.line,
              cornerRadius: 10,
            }}
          />

          <View layout={{ flexDirection: 'row', gap: 10 }}>
            <ActionButton
              label="Save"
              variant="secondary"
              flex={1}
              onPress={handleSave}
              palette={palette}
            />
            <ActionButton
              label="Test Connection"
              variant="primary"
              flex={2}
              onPress={handleTest}
              disabled={busy}
              palette={palette}
            />
          </View>
          <ActionButton
            label={`Sync Pending Items (${pendingTotal})`}
            variant="secondary"
            onPress={handleSyncNow}
            disabled={busy}
            palette={palette}
          />
          {status ? (
            <Text fontSize={13} color={palette.ink}>
              {status}
            </Text>
          ) : null}
        </Card>

        <Card palette={palette}>
          <Text fontSize={16} fontWeight="semibold" color={palette.ink}>
            Privacy &amp; Audio
          </Text>
          <Text fontSize={13} color={palette.dim}>
            Breathing detection is off by default and only opens the microphone when you start a breathing session or arm a bedtime window. Audio is analyzed in memory on your phone; raw recordings are never saved to disk or sent to Gotham.
          </Text>
        </Card>
      </ScrollViewContent>
    </ScrollView>
  )
}
