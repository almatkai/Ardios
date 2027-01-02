package com.ardia.settings

import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class SyncCodeReadingTest {
    private val long = "ardios-link:1:" + "eyJhIjp7InNlcnZlciI6Ijk".repeat(35)
    private val short = "ARDIOS-LINK:2:" + "MFRGGZDFMZTWQ2LK".repeat(15)

    @Test
    fun aFullSizeFrameReadsEvenTheLongestCode() {
        assertEquals(long, read(long, 1600, 1200, 0.55))
    }

    @Test
    fun aSmallFrameLosesTheLongestCode() {
        assertNotEquals(long, read(long, 640, 480, 0.55))
    }

    @Test
    fun aShortCodeReadsFromFurtherAway() {
        assertEquals(short, read(short, 1600, 1200, 0.3))
    }

    private fun read(text: String, width: Int, height: Int, share: Double): String? =
        QrDecoder().decode(frame(text, width, height, share), width, height, width)

    private fun frame(text: String, width: Int, height: Int, share: Double): ByteArray {
        val code = QRCodeWriter().encode(
            text,
            BarcodeFormat.QR_CODE,
            0,
            0,
            mapOf(EncodeHintType.MARGIN to 4, EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.L),
        )
        val scale = code.width / (height * share)
        val turn = Math.toRadians(4.0)
        val samples = 4
        return ByteArray(width * height) { at ->
            var light = 0.0
            for (sample in 0 until samples * samples) {
                val x = at % width + (sample % samples + 0.5) / samples * BLUR - width / 2.0
                val y = at / width + (sample / samples + 0.5) / samples * BLUR - height / 2.0
                val column = ((x * cos(turn) - y * sin(turn)) * scale + code.width / 2.0).toInt()
                val row = ((x * sin(turn) + y * cos(turn)) * scale + code.height / 2.0).toInt()
                val inside = column in 0 until code.width && row in 0 until code.height
                light += if (inside && code[column, row]) 40.0 else 210.0
            }
            (light / (samples * samples)).roundToInt().toByte()
        }
    }

    private companion object {
        const val BLUR = 1.6
    }
}
