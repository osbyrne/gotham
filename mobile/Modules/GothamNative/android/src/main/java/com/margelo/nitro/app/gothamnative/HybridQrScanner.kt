package com.margelo.nitro.app.gothamnative

import android.Manifest
import com.journeyapps.barcodescanner.ScanOptions
import com.margelo.nitro.core.Promise
import org.json.JSONObject

class HybridQrScanner : HybridQrScannerSpec() {
  companion object : HybridQrScannerSpec.Companion {
    override fun scanQrCode(): Promise<String> {
      if (!GothamNativeInitializer.hasPermission(Manifest.permission.CAMERA)) {
        val permPromise = Promise<String>()
        GothamNativeInitializer.requestPermissions(arrayOf(Manifest.permission.CAMERA)) {
          if (GothamNativeInitializer.hasPermission(Manifest.permission.CAMERA)) {
            launchScan(permPromise)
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
      launchScan(promise)
      return promise
    }

    private fun launchScan(promise: Promise<String>) {
      val options = ScanOptions().apply {
        setDesiredBarcodeFormats(ScanOptions.QR_CODE)
        setPrompt("Scan the QR code in Gotham Health")
        setBeepEnabled(false)
        setOrientationLocked(false)
      }
      GothamNativeInitializer.launchQrScan(options) { content ->
        if (content.isNullOrBlank()) {
          promise.resolve(JSONObject().put("cancelled", true).toString())
        } else {
          promise.resolve(
            JSONObject()
              .put("cancelled", false)
              .put("content", content)
              .toString()
          )
        }
      }
    }
  }
}
