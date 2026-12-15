import { useCallback, useEffect, useState } from 'react'
import { SleepMonitor } from 'app-gothamnative'
import { createBottomTabNavigator, NavigationContainer } from 'nitro-ui-navigation'
import {
  type HealthSummary,
  enqueueSleepSessions,
  fetchHealthSummary,
  flushOfflineQueues,
  loadSleepPreferences,
} from './api'
import calendarIcon from './assets/icons/calendar.svg'
import mealsIcon from './assets/icons/meals.svg'
import serverIcon from './assets/icons/server.svg'
import sleepIcon from './assets/icons/sleep.svg'
import { CalendarScreen } from './screens/CalendarScreen'
import { MealsScreen } from './screens/MealsScreen'
import { SettingsScreen } from './screens/SettingsScreen'
import { SleepScreen } from './screens/SleepScreen'
import type { SleepSessionRecord } from './sleepLogic'

const Tab = createBottomTabNavigator()

export function App() {
  const [summary, setSummary] = useState<HealthSummary | null>(null)

  const syncAll = useCallback(async () => {
    try {
      const drainedRaw = SleepMonitor.drainCompletedSessionsJson()
      if (drainedRaw) {
        const drained = JSON.parse(drainedRaw) as SleepSessionRecord[]
        if (Array.isArray(drained) && drained.length > 0) {
          enqueueSleepSessions(drained)
        }
      }
    } catch {
      // Ignore malformed local payload
    }
    try {
      await flushOfflineQueues()
      const fresh = await fetchHealthSummary()
      setSummary(fresh)
    } catch {
      // Server may be offline or unpaired yet; keep local UI usable
    }
  }, [])

  useEffect(() => {
    const prefs = loadSleepPreferences()
    SleepMonitor.setPassiveTrackingEnabled(prefs.passiveEnabled)
    SleepMonitor.configureArmedWindow(
      prefs.armedEnabled,
      prefs.armedStartHour,
      prefs.armedStartMinute,
      prefs.armedEndHour,
      prefs.armedEndMinute,
      prefs.listenBreathing,
    )
    syncAll()
  }, [syncAll])

  return (
    <NavigationContainer>
      <Tab.Navigator>
        <Tab.Screen
          name="Calendar"
          options={{ tabBarIcon: calendarIcon }}
        >
          {() => <CalendarScreen summary={summary} onSyncComplete={syncAll} />}
        </Tab.Screen>
        <Tab.Screen
          name="Sleep"
          options={{ tabBarIcon: sleepIcon }}
        >
          {() => <SleepScreen summary={summary} onSyncComplete={syncAll} />}
        </Tab.Screen>
        <Tab.Screen
          name="Meals"
          options={{ tabBarIcon: mealsIcon }}
        >
          {() => <MealsScreen summary={summary} onSyncComplete={syncAll} />}
        </Tab.Screen>
        <Tab.Screen
          name="Server"
          options={{ tabBarIcon: serverIcon }}
        >
          {() => <SettingsScreen onSyncComplete={syncAll} />}
        </Tab.Screen>
      </Tab.Navigator>
    </NavigationContainer>
  )
}
