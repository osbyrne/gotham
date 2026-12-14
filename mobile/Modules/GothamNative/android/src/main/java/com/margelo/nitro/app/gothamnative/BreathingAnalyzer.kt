package com.margelo.nitro.app.gothamnative

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.sqrt

data class BreathingBucket(
  val timestampIso: String,
  val bpm: Double?,
  val db: Double,
  val stillness: Double,
)

data class BreathingSnapshot(
  val avgBpm: Double?,
  val minBpm: Double?,
  val maxBpm: Double?,
  val regularity: Double?,
  val disturbanceCount: Int,
  val pauseEventCount: Int,
  val ambientDbAvg: Double?,
  val currentBpm: Double?,
  val buckets: List<BreathingBucket>,
)

/**
 * In-memory breathing pattern estimator operating on 16 kHz mono 16-bit PCM frames.
 * Raw audio is never stored or transmitted; only aggregate metrics and 5-minute summary buckets are kept.
 */
class BreathingAnalyzer(private val sampleRateHz: Int = 16000) {
  private val samplesPerEnvelopeStep = (sampleRateHz / ENVELOPE_RATE_HZ).coerceAtLeast(1)
  private var stepAccumSq = 0.0
  private var stepSampleCount = 0

  private val envelopeWindow = DoubleArray(WINDOW_STEPS)
  private var windowCount = 0
  private var windowHead = 0
  private var totalEnvelopeSteps = 0L

  private var smoothedRms = 0.0
  private var baselineDb = -55.0
  private var lastDisturbanceMs = -60_000L
  private var disturbanceCount = 0

  private var dbSum = 0.0
  private var dbCount = 0L

  private val bpmHistory = mutableListOf<Double>()
  private val regularityHistory = mutableListOf<Double>()
  private var lastBpm: Double? = null
  private var lastRegularity: Double? = null

  private var hadSteadyBreathingRecently = false
  private var quietStepsStreak = 0
  private var inPauseEpisode = false
  private var pauseEventCount = 0

  private var bucketStartMs = 0L
  private var bucketBpmSum = 0.0
  private var bucketBpmCount = 0
  private var bucketDbSum = 0.0
  private var bucketDbCount = 0
  private var bucketRegSum = 0.0
  private var bucketRegCount = 0
  private val buckets = mutableListOf<BreathingBucket>()

  @Synchronized
  fun processFrame(pcm: ShortArray, length: Int, nowMs: Long) {
    if (length <= 0) return
    if (bucketStartMs == 0L) {
      bucketStartMs = nowMs
    }

    var idx = 0
    while (idx < length) {
      val remainingInStep = samplesPerEnvelopeStep - stepSampleCount
      val take = minOf(remainingInStep, length - idx)
      var sumSq = 0.0
      for (i in 0 until take) {
        val v = pcm[idx + i].toDouble()
        sumSq += v * v
      }
      stepAccumSq += sumSq
      stepSampleCount += take
      idx += take

      if (stepSampleCount >= samplesPerEnvelopeStep) {
        val rms = sqrt(stepAccumSq / stepSampleCount)
        stepAccumSq = 0.0
        stepSampleCount = 0
        onEnvelopeStep(rms, nowMs)
      }
    }
  }

  private fun onEnvelopeStep(rms: Double, nowMs: Long) {
    val normRms = rms / 32768.0
    val db = 20.0 * log10(normRms.coerceAtLeast(1e-6))
    dbSum += db
    dbCount += 1
    bucketDbSum += db
    bucketDbCount += 1

    if (totalEnvelopeSteps == 0L) {
      smoothedRms = normRms
      baselineDb = db
    } else {
      smoothedRms = 0.35 * normRms + 0.65 * smoothedRms
      if (db < baselineDb + 10.0) {
        baselineDb = 0.01 * db + 0.99 * baselineDb
      }
    }

    if (db > -20.0 && db > baselineDb + 15.0 && nowMs - lastDisturbanceMs > 15_000L) {
      disturbanceCount += 1
      lastDisturbanceMs = nowMs
    }

    envelopeWindow[windowHead] = smoothedRms
    windowHead = (windowHead + 1) % WINDOW_STEPS
    if (windowCount < WINDOW_STEPS) {
      windowCount += 1
    }
    totalEnvelopeSteps += 1

    if (totalEnvelopeSteps % ANALYSIS_INTERVAL_STEPS == 0L && windowCount >= MIN_ANALYSIS_STEPS) {
      evaluateWindow()
    }

    if (nowMs - bucketStartMs >= BUCKET_MS) {
      flushBucket(nowMs)
    }
  }

  private fun evaluateWindow() {
    val n = windowCount
    val series = DoubleArray(n)
    val start = (windowHead - n + WINDOW_STEPS) % WINDOW_STEPS
    var mean = 0.0
    for (i in 0 until n) {
      val v = envelopeWindow[(start + i) % WINDOW_STEPS]
      series[i] = v
      mean += v
    }
    mean /= n

    var varianceSum = 0.0
    for (i in 0 until n) {
      val centered = series[i] - mean
      series[i] = centered
      varianceSum += centered * centered
    }
    val std = sqrt(varianceSum / n)

    if (std < 1e-5) {
      quietStepsStreak += ANALYSIS_INTERVAL_STEPS
      if (hadSteadyBreathingRecently && quietStepsStreak >= PAUSE_STEPS && !inPauseEpisode) {
        pauseEventCount += 1
        inPauseEpisode = true
      }
      return
    }

    quietStepsStreak = 0
    inPauseEpisode = false

    val minLag = 19 // ~31.6 BPM at 10 Hz
    val maxLag = minOf(100, n / 2) // ~6.0 BPM at 10 Hz
    val corrs = DoubleArray(maxLag + 1)
    var bestCorr = -1.0

    for (lag in minLag..maxLag) {
      var num = 0.0
      var denA = 0.0
      var denB = 0.0
      val count = n - lag
      for (i in 0 until count) {
        val a = series[i]
        val b = series[i + lag]
        num += a * b
        denA += a * a
        denB += b * b
      }
      val denom = sqrt(denA * denB)
      if (denom > 1e-12) {
        val corr = num / denom
        corrs[lag] = corr
        if (corr > bestCorr) {
          bestCorr = corr
        }
      }
    }

    // Prefer the shortest-lag (fundamental) local peak near bestCorr to avoid 2x subharmonic locks.
    var chosenLag = -1
    var chosenCorr = bestCorr
    if (bestCorr >= 0.25) {
      val threshold = bestCorr * 0.92
      for (lag in minLag..maxLag) {
        val c = corrs[lag]
        if (c >= threshold) {
          val prev = if (lag > minLag) corrs[lag - 1] else Double.NEGATIVE_INFINITY
          val next = if (lag < maxLag) corrs[lag + 1] else Double.NEGATIVE_INFINITY
          if (c >= prev && c >= next) {
            chosenLag = lag
            chosenCorr = c
            break
          }
        }
      }
    }

    if (chosenLag > 0 && chosenCorr >= 0.25) {
      val bpm = (60.0 * ENVELOPE_RATE_HZ) / chosenLag.toDouble()
      val reg = chosenCorr.coerceIn(0.0, 1.0)
      lastBpm = bpm
      lastRegularity = reg
      bpmHistory.add(bpm)
      regularityHistory.add(reg)
      bucketBpmSum += bpm
      bucketBpmCount += 1
      bucketRegSum += reg
      bucketRegCount += 1
      if (reg >= 0.35) {
        hadSteadyBreathingRecently = true
      }
    }
  }

  private fun flushBucket(nowMs: Long) {
    if (bucketDbCount > 0 && buckets.size < MAX_BUCKETS) {
      val avgBucketBpm = if (bucketBpmCount > 0) round1(bucketBpmSum / bucketBpmCount) else null
      val avgBucketDb = round1(bucketDbSum / bucketDbCount)
      val stillness = if (bucketRegCount > 0) {
        round2((bucketRegSum / bucketRegCount).coerceIn(0.0, 1.0))
      } else {
        0.5
      }
      buckets.add(
        BreathingBucket(
          timestampIso = formatIso(nowMs),
          bpm = avgBucketBpm,
          db = avgBucketDb,
          stillness = stillness,
        )
      )
    }
    bucketStartMs = nowMs
    bucketBpmSum = 0.0
    bucketBpmCount = 0
    bucketDbSum = 0.0
    bucketDbCount = 0
    bucketRegSum = 0.0
    bucketRegCount = 0
  }

  @Synchronized
  fun snapshot(nowMs: Long = System.currentTimeMillis()): BreathingSnapshot {
    if (bucketStartMs > 0L && bucketDbCount > 0 && buckets.isEmpty()) {
      flushBucket(nowMs)
    }
    val avgBpm = if (bpmHistory.isNotEmpty()) round1(bpmHistory.average()) else null
    val minBpm = bpmHistory.minOrNull()?.let(::round1)
    val maxBpm = bpmHistory.maxOrNull()?.let(::round1)
    val reg = if (regularityHistory.isNotEmpty()) round2(regularityHistory.average()) else null
    val ambientDb = if (dbCount > 0L) round1(dbSum / dbCount) else null
    return BreathingSnapshot(
      avgBpm = avgBpm,
      minBpm = minBpm,
      maxBpm = maxBpm,
      regularity = reg,
      disturbanceCount = disturbanceCount,
      pauseEventCount = pauseEventCount,
      ambientDbAvg = ambientDb,
      currentBpm = lastBpm?.let(::round1),
      buckets = buckets.toList(),
    )
  }

  private fun round1(v: Double): Double = kotlin.math.round(v * 10.0) / 10.0
  private fun round2(v: Double): Double = kotlin.math.round(v * 100.0) / 100.0

  private fun formatIso(ms: Long): String {
    val sdf = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US)
    return sdf.format(Date(ms))
  }

  companion object {
    const val ENVELOPE_RATE_HZ = 10
    const val WINDOW_STEPS = 30 * ENVELOPE_RATE_HZ
    const val MIN_ANALYSIS_STEPS = 20 * ENVELOPE_RATE_HZ
    const val ANALYSIS_INTERVAL_STEPS = 5 * ENVELOPE_RATE_HZ
    const val PAUSE_STEPS = 10 * ENVELOPE_RATE_HZ
    const val BUCKET_MS = 5 * 60 * 1000L
    const val MAX_BUCKETS = 144

    /** Utility used by tests to confirm peak autocorrelation quality on clean periods. */
    fun bpmError(measured: Double?, expected: Double): Double {
      return if (measured == null) Double.MAX_VALUE else abs(measured - expected)
    }
  }
}
