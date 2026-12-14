package com.example.mobile

import com.margelo.nitro.app.gothamnative.BreathingAnalyzer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.sin

class BreathingAnalyzerTest {
  @Test
  fun detectsSyntheticBreathingRateAndDisturbanceSpike() {
    val sampleRate = 16000
    val analyzer = BreathingAnalyzer(sampleRate)
    val chunk = ShortArray(1600) // 100 ms per chunk
    val breathHz = 0.25 // 15 breaths per minute (period = 4.0 s)
    var nowMs = 1_700_000_000_000L

    // Feed 35 seconds of amplitude-modulated carrier representing steady 15 BPM breathing
    for (step in 0 until 350) {
      val tSec = step * 0.1
      val env = 0.2 + 0.8 * (0.5 + 0.5 * sin(2.0 * PI * breathHz * tSec))
      for (i in chunk.indices) {
        val sampleT = tSec + i.toDouble() / sampleRate
        val carrier = sin(2.0 * PI * 220.0 * sampleT)
        chunk[i] = (env * carrier * 2400.0).toInt().toShort()
      }
      analyzer.processFrame(chunk, chunk.size, nowMs)
      nowMs += 100L
    }

    val snapBeforeSpike = analyzer.snapshot(nowMs)
    assertNotNull("Expected detected breathing BPM", snapBeforeSpike.avgBpm)
    val err = BreathingAnalyzer.bpmError(snapBeforeSpike.avgBpm, 15.0)
    assertTrue("Expected BPM near 15.0, got ${snapBeforeSpike.avgBpm}", err <= 1.0)
    assertTrue(
      "Expected high regularity, got ${snapBeforeSpike.regularity}",
      (snapBeforeSpike.regularity ?: 0.0) >= 0.75
    )

    // Inject a loud disturbance spike (> -20 dBFS and > +15 dB above baseline)
    for (i in chunk.indices) {
      val sampleT = i.toDouble() / sampleRate
      chunk[i] = (sin(2.0 * PI * 440.0 * sampleT) * 20000.0).toInt().toShort()
    }
    analyzer.processFrame(chunk, chunk.size, nowMs)

    val snapAfterSpike = analyzer.snapshot(nowMs + 100L)
    assertEquals(1, snapAfterSpike.disturbanceCount)
  }
}
