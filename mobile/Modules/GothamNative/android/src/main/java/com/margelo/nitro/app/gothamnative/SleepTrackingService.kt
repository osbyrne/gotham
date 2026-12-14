package com.margelo.nitro.app.gothamnative

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.margelo.nitro.core.Promise
import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.round

class SleepTrackingService : Service() {
  private var audioThread: Thread? = null
  private val stopRequested = AtomicBoolean(false)
  private var unlockReceiverRegistered = false

  private val unlockReceiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      if (intent.action != Intent.ACTION_USER_PRESENT) return
      val elapsed = System.currentTimeMillis() - activeStartedAtMs
      if (activeAutoStopOnUnlock && elapsed >= UNLOCK_GRACE_MS) {
        stopActiveSession(applicationContext, "Stopped automatically on phone unlock")
      }
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent?.action == ACTION_STOP_LISTENING) {
      stopActiveSession(applicationContext, "Stopped from notification")
      return START_NOT_STICKY
    }

    if (!activeRunning.get() || !activeMicListening.get()) {
      stopSelf()
      return START_NOT_STICKY
    }

    ensureChannel(this)
    val stopIntent = Intent(this, SleepTrackingService::class.java).apply {
      action = ACTION_STOP_LISTENING
    }
    val stopPending = PendingIntent.getService(
      this,
      101,
      stopIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

    val launchIntent = packageManager.getLaunchIntentForPackage(packageName)
    val launchPending = if (launchIntent != null) {
      PendingIntent.getActivity(
        this,
        102,
        launchIntent,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
      )
    } else null

    val notification = NotificationCompat.Builder(this, CHANNEL_ID)
      .setContentTitle("Gotham · Listening for breathing patterns")
      .setContentText("On-device audio analysis only. Tap Stop listening anytime.")
      .setSmallIcon(android.R.drawable.ic_btn_speak_now)
      .setOngoing(true)
      .setOnlyAlertOnce(true)
      .setContentIntent(launchPending)
      .addAction(0, "Stop listening", stopPending)
      .build()

    val fgsType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
    } else 0
    ServiceCompat.startForeground(this, NOTIFICATION_ID, notification, fgsType)

    if (!unlockReceiverRegistered) {
      ContextCompat.registerReceiver(
        this,
        unlockReceiver,
        IntentFilter(Intent.ACTION_USER_PRESENT),
        ContextCompat.RECEIVER_NOT_EXPORTED,
      )
      unlockReceiverRegistered = true
    }

    startAudioLoop()
    return START_NOT_STICKY
  }

  private fun startAudioLoop() {
    if (audioThread?.isAlive == true) return
    stopRequested.set(false)
    val thread = Thread({
      val sampleRate = 16000
      val minBuf = AudioRecord.getMinBufferSize(
        sampleRate,
        AudioFormat.CHANNEL_IN_MONO,
        AudioFormat.ENCODING_PCM_16BIT,
      ).coerceAtLeast(3200)
      val bufferSize = (minBuf * 2).coerceAtLeast(6400)

      if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
        != PackageManager.PERMISSION_GRANTED
      ) {
        stopActiveSession(applicationContext, "Microphone permission missing")
        return@Thread
      }

      var recorder: AudioRecord? = null
      try {
        recorder = AudioRecord(
          MediaRecorder.AudioSource.MIC,
          sampleRate,
          AudioFormat.CHANNEL_IN_MONO,
          AudioFormat.ENCODING_PCM_16BIT,
          bufferSize,
        )
        if (recorder.state != AudioRecord.STATE_INITIALIZED) {
          stopActiveSession(applicationContext, "Could not initialize microphone")
          return@Thread
        }
        recorder.startRecording()
        val pcm = ShortArray(1600)
        val analyzer = activeAnalyzer ?: BreathingAnalyzer(sampleRate)
        activeAnalyzer = analyzer
        val maxDurationMs = activeMaxHours.coerceIn(1, 16) * 3600_000L

        while (!stopRequested.get() && activeRunning.get() && activeMicListening.get()) {
          val now = System.currentTimeMillis()
          if (now - activeStartedAtMs >= maxDurationMs) {
            stopActiveSession(applicationContext, "Safety timeout reached")
            break
          }
          val read = recorder.read(pcm, 0, pcm.size)
          if (read > 0) {
            analyzer.processFrame(pcm, read, now)
          } else if (read < 0) {
            break
          }
        }
      } catch (_: SecurityException) {
        stopActiveSession(applicationContext, "Microphone access denied")
      } finally {
        try {
          recorder?.stop()
        } catch (_: Exception) {
        }
        try {
          recorder?.release()
        } catch (_: Exception) {
        }
      }
    }, "gotham-breathing-audio")
    thread.isDaemon = true
    audioThread = thread
    thread.start()
  }

  override fun onDestroy() {
    stopRequested.set(true)
    if (unlockReceiverRegistered) {
      try {
        unregisterReceiver(unlockReceiver)
      } catch (_: IllegalArgumentException) {
      }
      unlockReceiverRegistered = false
    }
    super.onDestroy()
  }

  companion object {
    private const val CHANNEL_ID = "gotham_sleep"
    private const val NOTIFICATION_ID = 4781
    private const val ACTION_STOP_LISTENING = "com.margelo.nitro.app.gothamnative.STOP_LISTENING"
    private const val UNLOCK_GRACE_MS = 5L * 60 * 1000

    private val lock = Any()
    private val activeRunning = AtomicBoolean(false)
    private val activeMicListening = AtomicBoolean(false)
    private val executor = Executors.newSingleThreadExecutor()

    @Volatile private var activeSessionId: String = ""
    @Volatile private var activeStartedAtMs: Long = 0L
    @Volatile private var activeAutoStopOnUnlock: Boolean = true
    @Volatile private var activeMaxHours: Int = 10
    @Volatile private var activeNote: String = ""
    @Volatile private var activeAnalyzer: BreathingAnalyzer? = null

    fun isRunning(): Boolean = activeRunning.get()

    fun startSession(
      context: Context,
      listenBreathing: Boolean,
      autoStopOnUnlock: Boolean,
      maxHours: Int,
      note: String = "",
    ): Boolean {
      val appCtx = context.applicationContext
      if (listenBreathing &&
        ContextCompat.checkSelfPermission(appCtx, Manifest.permission.RECORD_AUDIO)
        != PackageManager.PERMISSION_GRANTED
      ) {
        return false
      }
      synchronized(lock) {
        if (activeRunning.get()) {
          finalizeSessionLocked(appCtx, "Replaced by new session")
        }
        activeSessionId = "sleep-${UUID.randomUUID()}"
        activeStartedAtMs = System.currentTimeMillis()
        activeAutoStopOnUnlock = autoStopOnUnlock
        activeMaxHours = maxHours.coerceIn(1, 16)
        activeNote = note
        activeAnalyzer = if (listenBreathing) BreathingAnalyzer(16000) else null
        activeMicListening.set(listenBreathing)
        activeRunning.set(true)
      }
      if (listenBreathing) {
        val intent = Intent(appCtx, SleepTrackingService::class.java)
        ContextCompat.startForegroundService(appCtx, intent)
      }
      return true
    }

    fun stopActiveSession(context: Context, reason: String = ""): JSONObject? {
      val appCtx = context.applicationContext
      val session = synchronized(lock) {
        if (!activeRunning.get()) return@synchronized null
        finalizeSessionLocked(appCtx, reason)
      }
      appCtx.stopService(Intent(appCtx, SleepTrackingService::class.java))
      return session
    }

    fun stopActiveSessionAsync(context: Context): Promise<String> {
      val appCtx = context.applicationContext
      return Promise.parallel(executor) {
        stopActiveSession(appCtx, "Stopped by user")?.toString() ?: ""
      }
    }

    private fun finalizeSessionLocked(context: Context, reason: String): JSONObject {
      val endedMs = System.currentTimeMillis()
      val startedMs = activeStartedAtMs
      val durationMinutes = ((endedMs - startedMs) / 60_000L).toInt().coerceIn(0, 2880)
      val micUsed = activeMicListening.get()
      val snap = activeAnalyzer?.snapshot(endedMs)

      activeRunning.set(false)
      activeMicListening.set(false)
      activeAnalyzer = null

      val samples = JSONArray()
      if (snap != null) {
        for (b in snap.buckets) {
          val obj = JSONObject()
            .put("t", b.timestampIso)
            .put("db", b.db)
            .put("stillness", b.stillness)
          if (b.bpm != null) obj.put("bpm", b.bpm) else obj.put("bpm", JSONObject.NULL)
          samples.put(obj)
        }
      }

      val notes = listOf(activeNote, reason).filter { it.isNotBlank() }.joinToString(" · ")
      val tz = TimeZone.getDefault()
      val session = JSONObject()
        .put("external_id", activeSessionId)
        .put("started_at", formatIso(startedMs, tz))
        .put("ended_at", formatIso(endedMs, tz))
        .put("duration_minutes", durationMinutes)
        .put("mode", if (micUsed) "audio_breathing" else "manual")
        .put("breathing_enabled", micUsed)
        .put("disturbance_count", snap?.disturbanceCount ?: 0)
        .put("pause_event_count", snap?.pauseEventCount ?: 0)
        .put("confidence", if (micUsed && snap?.avgBpm != null) 0.88 else 0.78)
        .put("notes", notes)
        .put("samples", samples)

      if (snap?.avgBpm != null) session.put("avg_breathing_bpm", snap.avgBpm)
      if (snap?.minBpm != null) session.put("min_breathing_bpm", snap.minBpm)
      if (snap?.maxBpm != null) session.put("max_breathing_bpm", snap.maxBpm)
      if (snap?.regularity != null) session.put("breathing_regularity", snap.regularity)
      if (snap?.ambientDbAvg != null) session.put("ambient_db_avg", snap.ambientDbAvg)

      PassiveSleepTracker.recordCompletedSession(context, session)
      return session
    }

    fun getStatusJson(context: Context): String {
      val running = activeRunning.get()
      val micActive = running && activeMicListening.get()
      val snap = if (micActive) activeAnalyzer?.snapshot() else null
      val elapsedMinutes = if (running) {
        round(((System.currentTimeMillis() - activeStartedAtMs) / 60_000.0) * 10.0) / 10.0
      } else 0.0
      val armed = PassiveSleepTracker.getArmedConfig(context)
      return JSONObject()
        .put("active", running)
        .put("micActive", micActive)
        .put("startedAt", if (running) formatIso(activeStartedAtMs, TimeZone.getDefault()) else JSONObject.NULL)
        .put("elapsedMinutes", elapsedMinutes)
        .put("currentBpm", snap?.currentBpm ?: snap?.avgBpm ?: JSONObject.NULL)
        .put("regularity", snap?.regularity ?: JSONObject.NULL)
        .put("disturbanceCount", snap?.disturbanceCount ?: 0)
        .put("pauseEventCount", snap?.pauseEventCount ?: 0)
        .put("passiveEnabled", PassiveSleepTracker.isPassiveEnabled(context))
        .put("armedWindow", armed)
        .toString()
    }

    private fun ensureChannel(context: Context) {
      val nm = context.getSystemService(NotificationManager::class.java) ?: return
      if (nm.getNotificationChannel(CHANNEL_ID) == null) {
        val ch = NotificationChannel(
          CHANNEL_ID,
          "Sleep & Breathing Monitor",
          NotificationManager.IMPORTANCE_LOW,
        ).apply {
          description = "Shown only while Gotham is listening for breathing patterns."
        }
        nm.createNotificationChannel(ch)
      }
    }

    private fun formatIso(ms: Long, tz: TimeZone): String {
      val sdf = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US)
      sdf.timeZone = tz
      return sdf.format(Date(ms))
    }
  }
}
