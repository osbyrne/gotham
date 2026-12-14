package com.margelo.nitro.app.gothamnative

import android.Manifest
import android.os.Build
import com.margelo.nitro.core.Promise

class HybridSleepMonitor : HybridSleepMonitorSpec() {
  companion object : HybridSleepMonitorSpec.Companion {
    override fun hasMicrophonePermission(): Boolean {
      return GothamNativeInitializer.hasPermission(Manifest.permission.RECORD_AUDIO)
    }

    override fun requestMicrophonePermission(): Promise<Boolean> {
      if (hasMicrophonePermission()) return Promise.resolved(true)
      val promise = Promise<Boolean>()
      GothamNativeInitializer.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO)) { res ->
        promise.resolve(res[Manifest.permission.RECORD_AUDIO] == true || hasMicrophonePermission())
      }
      return promise
    }

    override fun hasNotificationPermission(): Boolean {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return true
      return GothamNativeInitializer.hasPermission(Manifest.permission.POST_NOTIFICATIONS)
    }

    override fun requestNotificationPermission(): Promise<Boolean> {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || hasNotificationPermission()) {
        return Promise.resolved(true)
      }
      val promise = Promise<Boolean>()
      GothamNativeInitializer.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS)) { res ->
        promise.resolve(
          res[Manifest.permission.POST_NOTIFICATIONS] == true || hasNotificationPermission()
        )
      }
      return promise
    }

    override fun setPassiveTrackingEnabled(enabled: Boolean) {
      PassiveSleepTracker.setPassiveEnabled(GothamNativeInitializer.requireAppContext(), enabled)
    }

    override fun getPassiveTrackingEnabled(): Boolean {
      return PassiveSleepTracker.isPassiveEnabled(GothamNativeInitializer.requireAppContext())
    }

    override fun configureArmedWindow(
      enabled: Boolean,
      startHour: Double,
      startMinute: Double,
      endHour: Double,
      endMinute: Double,
      listenBreathing: Boolean,
    ) {
      PassiveSleepTracker.configureArmedWindow(
        GothamNativeInitializer.requireAppContext(),
        enabled,
        startHour.toInt(),
        startMinute.toInt(),
        endHour.toInt(),
        endMinute.toInt(),
        listenBreathing,
      )
    }

    override fun startSleepSession(
      listenBreathing: Boolean,
      autoStopOnUnlock: Boolean,
      maxHours: Double,
    ): Promise<Boolean> {
      val ctx = GothamNativeInitializer.requireAppContext()
      if (!listenBreathing) {
        val started = SleepTrackingService.startSession(
          context = ctx,
          listenBreathing = false,
          autoStopOnUnlock = autoStopOnUnlock,
          maxHours = maxHours.toInt(),
        )
        return Promise.resolved(started)
      }
      if (hasMicrophonePermission()) {
        val started = SleepTrackingService.startSession(
          context = ctx,
          listenBreathing = true,
          autoStopOnUnlock = autoStopOnUnlock,
          maxHours = maxHours.toInt(),
        )
        return Promise.resolved(started)
      }
      val promise = Promise<Boolean>()
      val perms = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        arrayOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.POST_NOTIFICATIONS)
      } else {
        arrayOf(Manifest.permission.RECORD_AUDIO)
      }
      GothamNativeInitializer.requestPermissions(perms) {
        if (hasMicrophonePermission()) {
          promise.resolve(
            SleepTrackingService.startSession(
              context = ctx,
              listenBreathing = true,
              autoStopOnUnlock = autoStopOnUnlock,
              maxHours = maxHours.toInt(),
            )
          )
        } else {
          promise.resolve(false)
        }
      }
      return promise
    }

    override fun stopSleepSession(): Promise<String> {
      return SleepTrackingService.stopActiveSessionAsync(GothamNativeInitializer.requireAppContext())
    }

    override fun getSessionStatusJson(): String {
      return SleepTrackingService.getStatusJson(GothamNativeInitializer.requireAppContext())
    }

    override fun getEstimatedScheduleJson(): String {
      return PassiveSleepTracker.getEstimatedScheduleJson(GothamNativeInitializer.requireAppContext())
    }

    override fun drainCompletedSessionsJson(): String {
      return PassiveSleepTracker.drainPendingSessionsJson(GothamNativeInitializer.requireAppContext())
    }
  }
}
