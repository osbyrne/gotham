package com.margelo.nitro.app.gothamnative

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.UUID
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

object PassiveSleepTracker {
  private const val PREFS_NAME = "gotham_sleep_tracker"
  private const val KEY_PASSIVE_ENABLED = "passive_enabled"
  private const val KEY_SCREEN_OFF_MS = "screen_off_ms"
  private const val KEY_ARMED_CONFIG = "armed_config"
  private const val KEY_HISTORY = "session_history"
  private const val KEY_PENDING = "pending_sessions"

  private const val MIN_NIGHT_GAP_MS = 3L * 60 * 60 * 1000
  private const val MIN_ANYTIME_GAP_MS = 4L * 60 * 60 * 1000
  private const val MAX_SLEEP_GAP_MS = 18L * 60 * 60 * 1000

  private var registered = false

  private val screenReceiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      val appCtx = context.applicationContext
      when (intent.action) {
        Intent.ACTION_SCREEN_OFF -> onScreenOff(appCtx, System.currentTimeMillis())
        Intent.ACTION_SCREEN_ON, Intent.ACTION_USER_PRESENT -> {
          onScreenActive(appCtx, System.currentTimeMillis())
        }
      }
    }
  }

  private fun prefs(context: Context) =
    context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

  @Synchronized
  fun isPassiveEnabled(context: Context): Boolean {
    return prefs(context).getBoolean(KEY_PASSIVE_ENABLED, true)
  }

  @Synchronized
  fun setPassiveEnabled(context: Context, enabled: Boolean) {
    prefs(context).edit().putBoolean(KEY_PASSIVE_ENABLED, enabled).apply()
    if (!enabled) {
      prefs(context).edit().remove(KEY_SCREEN_OFF_MS).apply()
    }
    syncRegistration(context)
  }

  @Synchronized
  fun syncRegistration(context: Context) {
    val appCtx = context.applicationContext
    val shouldListen = isPassiveEnabled(appCtx) || getArmedConfig(appCtx).optBoolean("enabled", false)
    if (shouldListen && !registered) {
      val filter = IntentFilter().apply {
        addAction(Intent.ACTION_SCREEN_OFF)
        addAction(Intent.ACTION_SCREEN_ON)
        addAction(Intent.ACTION_USER_PRESENT)
      }
      ContextCompat.registerReceiver(
        appCtx,
        screenReceiver,
        filter,
        ContextCompat.RECEIVER_NOT_EXPORTED
      )
      registered = true
    } else if (!shouldListen && registered) {
      try {
        appCtx.unregisterReceiver(screenReceiver)
      } catch (_: IllegalArgumentException) {
      }
      registered = false
    }
  }

  @Synchronized
  fun configureArmedWindow(
    context: Context,
    enabled: Boolean,
    startHour: Int,
    startMinute: Int,
    endHour: Int,
    endMinute: Int,
    listenBreathing: Boolean,
  ) {
    val obj = JSONObject()
      .put("enabled", enabled)
      .put("startHour", startHour.coerceIn(0, 23))
      .put("startMinute", startMinute.coerceIn(0, 59))
      .put("endHour", endHour.coerceIn(0, 23))
      .put("endMinute", endMinute.coerceIn(0, 59))
      .put("listenBreathing", listenBreathing)
    prefs(context).edit().putString(KEY_ARMED_CONFIG, obj.toString()).apply()
    syncRegistration(context)
  }

  @Synchronized
  fun getArmedConfig(context: Context): JSONObject {
    val raw = prefs(context).getString(KEY_ARMED_CONFIG, "") ?: ""
    return try {
      if (raw.isEmpty()) JSONObject() else JSONObject(raw)
    } catch (_: Exception) {
      JSONObject()
    }
  }

  @Synchronized
  private fun onScreenOff(context: Context, nowMs: Long) {
    val p = prefs(context)
    if (isPassiveEnabled(context) && !p.contains(KEY_SCREEN_OFF_MS)) {
      p.edit().putLong(KEY_SCREEN_OFF_MS, nowMs).apply()
    }
    maybeStartArmedSession(context, nowMs)
  }

  @Synchronized
  private fun onScreenActive(context: Context, nowMs: Long) {
    val p = prefs(context)
    val offMs = p.getLong(KEY_SCREEN_OFF_MS, -1L)
    if (offMs > 0L) {
      p.edit().remove(KEY_SCREEN_OFF_MS).apply()
      if (isPassiveEnabled(context)) {
        evaluateSleepGap(offMs, nowMs, TimeZone.getDefault())?.let { session ->
          recordCompletedSession(context, session)
        }
      }
    }
  }

  private fun maybeStartArmedSession(context: Context, nowMs: Long) {
    val cfg = getArmedConfig(context)
    if (!cfg.optBoolean("enabled", false) || !cfg.optBoolean("listenBreathing", false)) return
    if (SleepTrackingService.isRunning()) return
    if (!GothamNativeInitializer.hasPermission(android.Manifest.permission.RECORD_AUDIO)) return

    val cal = Calendar.getInstance().apply { timeInMillis = nowMs }
    val minuteOfDay = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
    val startMin = cfg.optInt("startHour", 22) * 60 + cfg.optInt("startMinute", 30)
    val endMin = cfg.optInt("endHour", 7) * 60 + cfg.optInt("endMinute", 30)
    if (!isMinuteInWindow(minuteOfDay, startMin, endMin)) return

    SleepTrackingService.startSession(
      context = context,
      listenBreathing = true,
      autoStopOnUnlock = true,
      maxHours = 10,
      note = "Armed bedtime window",
    )
  }

  internal fun isMinuteInWindow(minute: Int, startMin: Int, endMin: Int): Boolean {
    return if (startMin <= endMin) {
      minute in startMin..endMin
    } else {
      minute >= startMin || minute <= endMin
    }
  }

  internal fun evaluateSleepGap(offMs: Long, onMs: Long, tz: TimeZone): JSONObject? {
    val gapMs = onMs - offMs
    if (gapMs < MIN_NIGHT_GAP_MS || gapMs > MAX_SLEEP_GAP_MS) return null
    val cal = Calendar.getInstance(tz).apply { timeInMillis = offMs }
    val startHour = cal.get(Calendar.HOUR_OF_DAY)
    val isNightStart = startHour >= 19 || startHour <= 6
    if (!isNightStart && gapMs < MIN_ANYTIME_GAP_MS) return null

    val durationMinutes = (gapMs / 60_000L).toInt().coerceIn(1, 1440)
    val confidence = if (isNightStart && durationMinutes >= 240) 0.72 else 0.55
    return JSONObject()
      .put("external_id", "passive-${offMs / 60_000L}")
      .put("started_at", formatIso(offMs, tz))
      .put("ended_at", formatIso(onMs, tz))
      .put("duration_minutes", durationMinutes)
      .put("mode", "passive")
      .put("breathing_enabled", false)
      .put("disturbance_count", 0)
      .put("pause_event_count", 0)
      .put("confidence", confidence)
      .put("notes", "Estimated from overnight screen-off period")
      .put("samples", JSONArray())
  }

  @Synchronized
  fun recordCompletedSession(context: Context, session: JSONObject) {
    if (!session.has("external_id")) {
      session.put("external_id", "sleep-${UUID.randomUUID()}")
    }
    val p = prefs(context)
    val history = parseArray(p.getString(KEY_HISTORY, "[]"))
    val extId = session.optString("external_id")
    val nextHistory = JSONArray().put(session)
    for (i in 0 until history.length()) {
      val item = history.optJSONObject(i) ?: continue
      if (item.optString("external_id") != extId) {
        nextHistory.put(item)
      }
      if (nextHistory.length() >= 60) break
    }

    val pending = parseArray(p.getString(KEY_PENDING, "[]"))
    val nextPending = JSONArray()
    for (i in 0 until pending.length()) {
      val item = pending.optJSONObject(i) ?: continue
      if (item.optString("external_id") != extId) {
        nextPending.put(item)
      }
    }
    nextPending.put(session)

    p.edit()
      .putString(KEY_HISTORY, nextHistory.toString())
      .putString(KEY_PENDING, nextPending.toString())
      .apply()
  }

  @Synchronized
  fun drainPendingSessionsJson(context: Context): String {
    val p = prefs(context)
    val raw = p.getString(KEY_PENDING, "[]") ?: "[]"
    p.edit().putString(KEY_PENDING, "[]").apply()
    return raw
  }

  @Synchronized
  fun getEstimatedScheduleJson(context: Context): String {
    val history = parseArray(prefs(context).getString(KEY_HISTORY, "[]"))
    val bedtimes = mutableListOf<Int>()
    val wakes = mutableListOf<Int>()
    val durations = mutableListOf<Int>()
    val bpms = mutableListOf<Double>()

    val cutoffMs = System.currentTimeMillis() - 14L * 24 * 60 * 60 * 1000
    for (i in 0 until history.length()) {
      val s = history.optJSONObject(i) ?: continue
      val dur = s.optInt("duration_minutes", 0)
      if (dur < 60) continue
      val endedMs = parseIsoMillis(s.optString("ended_at"))
      if (endedMs in 1 until cutoffMs) continue
      parseClockMinutes(s.optString("started_at"))?.let(bedtimes::add)
      parseClockMinutes(s.optString("ended_at"))?.let(wakes::add)
      durations.add(dur)
      if (!s.isNull("avg_breathing_bpm")) {
        bpms.add(s.optDouble("avg_breathing_bpm"))
      }
    }

    val out = JSONObject()
      .put("sample_count", durations.size)
      .put("typical_bedtime", circularMeanClock(bedtimes) ?: JSONObject.NULL)
      .put("typical_wake_time", circularMeanClock(wakes) ?: JSONObject.NULL)
      .put(
        "avg_duration_minutes",
        if (durations.isEmpty()) JSONObject.NULL else durations.sum() / durations.size
      )
      .put(
        "avg_breathing_bpm",
        if (bpms.isEmpty()) JSONObject.NULL else kotlin.math.round(bpms.average() * 10.0) / 10.0
      )
    return out.toString()
  }

  private fun parseArray(raw: String?): JSONArray {
    return try {
      if (raw.isNullOrBlank()) JSONArray() else JSONArray(raw)
    } catch (_: Exception) {
      JSONArray()
    }
  }

  private fun parseClockMinutes(iso: String): Int? {
    val idx = iso.indexOf('T').let { if (it >= 0) it else iso.indexOf(' ') }
    if (idx < 0 || idx + 5 >= iso.length) return null
    val h = iso.substring(idx + 1, idx + 3).toIntOrNull() ?: return null
    val m = iso.substring(idx + 4, idx + 6).toIntOrNull() ?: return null
    return if (h in 0..23 && m in 0..59) h * 60 + m else null
  }

  private fun circularMeanClock(values: List<Int>): String? {
    if (values.isEmpty()) return null
    var sumSin = 0.0
    var sumCos = 0.0
    for (m in values) {
      val angle = (m / 1440.0) * 2.0 * Math.PI
      sumSin += sin(angle)
      sumCos += cos(angle)
    }
    var angle = atan2(sumSin, sumCos)
    if (angle < 0.0) angle += 2.0 * Math.PI
    val mins = (((angle / (2.0 * Math.PI)) * 1440.0).roundToInt() % 1440 + 1440) % 1440
    return String.format(Locale.US, "%02d:%02d", mins / 60, mins % 60)
  }

  private fun parseIsoMillis(iso: String): Long {
    return try {
      SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US).parse(iso)?.time ?: 0L
    } catch (_: Exception) {
      0L
    }
  }

  private fun formatIso(ms: Long, tz: TimeZone): String {
    val sdf = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US)
    sdf.timeZone = tz
    return sdf.format(Date(ms))
  }
}
