package com.margelo.nitro.app.gothamnative

import android.Manifest
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.net.Uri
import android.util.Base64
import androidx.core.content.FileProvider
import androidx.exifinterface.media.ExifInterface
import com.margelo.nitro.core.ArrayBuffer
import com.margelo.nitro.core.Promise
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.UUID
import java.util.concurrent.Executors

class HybridMealCamera : HybridMealCameraSpec() {
  companion object : HybridMealCameraSpec.Companion {
    private val ioExecutor = Executors.newSingleThreadExecutor()

    private fun mealsDir(context: Context): File {
      return File(context.filesDir, "meals").apply { mkdirs() }
    }

    private fun captureCacheDir(context: Context): File {
      return File(context.cacheDir, "meal_captures").apply { mkdirs() }
    }

    private fun resolveMealFile(context: Context, filePath: String): File {
      val root = mealsDir(context).canonicalFile
      val target = File(filePath).canonicalFile
      require(target.path.startsWith(root.path + File.separator)) {
        "Photo path must reside inside meals directory"
      }
      return target
    }

    override fun captureMealPhoto(): Promise<String> {
      val ctx = GothamNativeInitializer.requireAppContext()
      if (!GothamNativeInitializer.hasPermission(Manifest.permission.CAMERA)) {
        val permPromise = Promise<String>()
        GothamNativeInitializer.requestPermissions(arrayOf(Manifest.permission.CAMERA)) {
          if (GothamNativeInitializer.hasPermission(Manifest.permission.CAMERA)) {
            launchCaptureInternal(ctx, permPromise)
          } else {
            permPromise.resolve(
              JSONObject()
                .put("cancelled", true)
                .put("error", "Camera permission denied")
                .toString()
            )
          }
        }
        return permPromise
      }
      val promise = Promise<String>()
      launchCaptureInternal(ctx, promise)
      return promise
    }

    private fun launchCaptureInternal(ctx: Context, promise: Promise<String>) {
      val tempFile = File(captureCacheDir(ctx), "capture-${UUID.randomUUID()}.jpg")
      val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.fileprovider", tempFile)
      GothamNativeInitializer.launchTakePicture(uri) { saved ->
        if (!saved || !tempFile.exists() || tempFile.length() == 0L) {
          tempFile.delete()
          promise.resolve(JSONObject().put("cancelled", true).toString())
          return@launchTakePicture
        }
        ioExecutor.execute {
          try {
            val result = processPhotoUri(ctx, uri, tempFile)
            tempFile.delete()
            promise.resolve(result.toString())
          } catch (err: Throwable) {
            tempFile.delete()
            promise.reject(err)
          }
        }
      }
    }

    override fun pickMealPhoto(): Promise<String> {
      val ctx = GothamNativeInitializer.requireAppContext()
      val promise = Promise<String>()
      GothamNativeInitializer.launchPickImage { uri ->
        if (uri == null) {
          promise.resolve(JSONObject().put("cancelled", true).toString())
          return@launchPickImage
        }
        ioExecutor.execute {
          try {
            val result = processPhotoUri(ctx, uri, null)
            promise.resolve(result.toString())
          } catch (err: Throwable) {
            promise.reject(err)
          }
        }
      }
      return promise
    }

    private fun processPhotoUri(context: Context, uri: Uri, directFile: File?): JSONObject {
      val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
      openInput(context, uri, directFile).use { stream ->
        BitmapFactory.decodeStream(stream, null, bounds)
      }
      require(bounds.outWidth > 0 && bounds.outHeight > 0) { "Could not decode selected image" }

      var sampleSize = 1
      val maxOrig = maxOf(bounds.outWidth, bounds.outHeight)
      while (maxOrig / (sampleSize * 2) >= 1440) {
        sampleSize *= 2
      }

      val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
      val decoded = openInput(context, uri, directFile).use { stream ->
        BitmapFactory.decodeStream(stream, null, decodeOpts)
      } ?: error("Failed to decode meal photo")

      var orientation = ExifInterface.ORIENTATION_NORMAL
      var exifTimestamp: String? = null
      try {
        openInput(context, uri, directFile).use { stream ->
          val exif = ExifInterface(stream)
          orientation = exif.getAttributeInt(
            ExifInterface.TAG_ORIENTATION,
            ExifInterface.ORIENTATION_NORMAL,
          )
          exifTimestamp = parseExifDateIso(
            exif.getAttribute(ExifInterface.TAG_DATETIME_ORIGINAL)
              ?: exif.getAttribute(ExifInterface.TAG_DATETIME)
          )
        }
      } catch (_: Exception) {
      }

      val oriented = applyExifOrientation(decoded, orientation)
      if (oriented !== decoded) decoded.recycle()

      val scaled = scaleDownMax(oriented, 1440)
      if (scaled !== oriented) oriented.recycle()

      val outFile = File(mealsDir(context), "${UUID.randomUUID()}.jpg")
      FileOutputStream(outFile).use { out ->
        scaled.compress(Bitmap.CompressFormat.JPEG, 82, out)
      }
      val width = scaled.width
      val height = scaled.height
      scaled.recycle()

      val capturedAt = exifTimestamp ?: formatNowIso()
      return JSONObject()
        .put("cancelled", false)
        .put("filePath", outFile.absolutePath)
        .put("mimeType", "image/jpeg")
        .put("width", width)
        .put("height", height)
        .put("sizeBytes", outFile.length())
        .put("capturedAt", capturedAt)
    }

    private fun openInput(context: Context, uri: Uri, directFile: File?) =
      if (directFile != null) directFile.inputStream()
      else context.contentResolver.openInputStream(uri)
        ?: error("Unable to open image stream")

    private fun applyExifOrientation(bitmap: Bitmap, orientation: Int): Bitmap {
      val matrix = Matrix()
      when (orientation) {
        ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
        ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
        ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
        ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.postScale(-1f, 1f)
        ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.postScale(1f, -1f)
        else -> return bitmap
      }
      return Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
    }

    private fun scaleDownMax(bitmap: Bitmap, maxDim: Int): Bitmap {
      val largest = maxOf(bitmap.width, bitmap.height)
      if (largest <= maxDim) return bitmap
      val ratio = maxDim.toFloat() / largest.toFloat()
      val targetW = (bitmap.width * ratio).toInt().coerceAtLeast(1)
      val targetH = (bitmap.height * ratio).toInt().coerceAtLeast(1)
      return Bitmap.createScaledBitmap(bitmap, targetW, targetH, true)
    }

    private fun parseExifDateIso(raw: String?): String? {
      if (raw.isNullOrBlank()) return null
      return try {
        val parsed = SimpleDateFormat("yyyy:MM:dd HH:mm:ss", Locale.US).parse(raw.trim()) ?: return null
        SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US).format(parsed)
      } catch (_: Exception) {
        null
      }
    }

    private fun formatNowIso(): String {
      return SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US).format(Date())
    }

    override fun readPhotoBase64(filePath: String): Promise<String> {
      val ctx = GothamNativeInitializer.requireAppContext()
      return Promise.parallel(ioExecutor) {
        val file = resolveMealFile(ctx, filePath)
        val bytes = file.readBytes()
        Base64.encodeToString(bytes, Base64.NO_WRAP)
      }
    }

    override fun readPhotoBytes(filePath: String): Promise<ArrayBuffer> {
      val ctx = GothamNativeInitializer.requireAppContext()
      return Promise.parallel(ioExecutor) {
        val file = resolveMealFile(ctx, filePath)
        ArrayBuffer.copy(file.readBytes())
      }
    }

    override fun deleteLocalPhoto(filePath: String) {
      if (filePath.isBlank()) return
      try {
        val ctx = GothamNativeInitializer.requireAppContext()
        val file = resolveMealFile(ctx, filePath)
        file.delete()
      } catch (_: Exception) {
      }
    }
  }
}
