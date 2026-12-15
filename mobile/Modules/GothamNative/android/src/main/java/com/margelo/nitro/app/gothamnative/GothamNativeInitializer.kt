package com.margelo.nitro.app.gothamnative

import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import com.margelo.nitroui.runtime.NitroActivity
import com.margelo.nitroui.runtime.NitroActivityInitializer
import java.lang.ref.WeakReference

object GothamNativeInitializer : NitroActivityInitializer {
  @Volatile
  internal var appContext: Context? = null
    private set

  private val mainHandler = Handler(Looper.getMainLooper())
  private var activityRef: WeakReference<NitroActivity>? = null
  private var permissionLauncher: ActivityResultLauncher<Array<String>>? = null
  private var takePictureLauncher: ActivityResultLauncher<Uri>? = null
  private var pickMediaLauncher: ActivityResultLauncher<PickVisualMediaRequest>? = null
  private var scanQrLauncher: ActivityResultLauncher<ScanOptions>? = null

  private var pendingPermissions: ((Map<String, Boolean>) -> Unit)? = null
  private var pendingPhotoCapture: ((Boolean) -> Unit)? = null
  private var pendingPhotoPick: ((Uri?) -> Unit)? = null
  private var pendingQrScan: ((String?) -> Unit)? = null

  override fun onCreate(activity: NitroActivity) {
    val ctx = activity.applicationContext
    appContext = ctx
    activityRef = WeakReference(activity)

    permissionLauncher = activity.registerForActivityResult(
      ActivityResultContracts.RequestMultiplePermissions()
    ) { result ->
      val cb = pendingPermissions
      pendingPermissions = null
      cb?.invoke(result)
    }

    takePictureLauncher = activity.registerForActivityResult(
      ActivityResultContracts.TakePicture()
    ) { saved ->
      val cb = pendingPhotoCapture
      pendingPhotoCapture = null
      cb?.invoke(saved)
    }

    pickMediaLauncher = activity.registerForActivityResult(
      ActivityResultContracts.PickVisualMedia()
    ) { uri ->
      val cb = pendingPhotoPick
      pendingPhotoPick = null
      cb?.invoke(uri)
    }

    scanQrLauncher = activity.registerForActivityResult(
      ScanContract()
    ) { result ->
      val cb = pendingQrScan
      pendingQrScan = null
      cb?.invoke(result?.contents)
    }

    PassiveSleepTracker.syncRegistration(ctx)
  }

  internal fun requireAppContext(): Context {
    return appContext ?: error("GothamNativeInitializer has not been initialized yet.")
  }

  internal fun currentActivity(): NitroActivity? {
    val act = activityRef?.get() ?: return null
    return if (act.isDestroyed || act.isFinishing) null else act
  }

  internal fun hasPermission(permission: String): Boolean {
    val ctx = appContext ?: return false
    return ContextCompat.checkSelfPermission(ctx, permission) == PackageManager.PERMISSION_GRANTED
  }

  internal fun requestPermissions(
    permissions: Array<String>,
    callback: (Map<String, Boolean>) -> Unit,
  ) {
    mainHandler.post {
      val launcher = permissionLauncher
      if (launcher == null || currentActivity() == null) {
        callback(permissions.associateWith { hasPermission(it) })
        return@post
      }
      if (pendingPermissions != null) {
        callback(emptyMap())
        return@post
      }
      pendingPermissions = callback
      launcher.launch(permissions)
    }
  }

  internal fun launchTakePicture(uri: Uri, callback: (Boolean) -> Unit) {
    mainHandler.post {
      val launcher = takePictureLauncher
      if (launcher == null || currentActivity() == null || pendingPhotoCapture != null) {
        callback(false)
        return@post
      }
      pendingPhotoCapture = callback
      launcher.launch(uri)
    }
  }

  internal fun launchPickImage(callback: (Uri?) -> Unit) {
    mainHandler.post {
      val launcher = pickMediaLauncher
      if (launcher == null || currentActivity() == null || pendingPhotoPick != null) {
        callback(null)
        return@post
      }
      pendingPhotoPick = callback
      launcher.launch(
        PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
      )
    }
  }

  internal fun launchQrScan(options: ScanOptions, callback: (String?) -> Unit) {
    mainHandler.post {
      val launcher = scanQrLauncher
      if (launcher == null || currentActivity() == null || pendingQrScan != null) {
        callback(null)
        return@post
      }
      pendingQrScan = callback
      launcher.launch(options)
    }
  }
}
