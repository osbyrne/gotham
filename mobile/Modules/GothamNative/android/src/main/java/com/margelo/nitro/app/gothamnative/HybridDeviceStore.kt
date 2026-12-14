package com.margelo.nitro.app.gothamnative

import android.content.Context

class HybridDeviceStore : HybridDeviceStoreSpec() {
  companion object : HybridDeviceStoreSpec.Companion {
    private const val PREFS_NAME = "gotham_prefs"

    private fun prefs() = GothamNativeInitializer
      .requireAppContext()
      .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun getString(key: String): String {
      return prefs().getString(key, "") ?: ""
    }

    override fun setString(key: String, value: String) {
      prefs().edit().putString(key, value).apply()
    }

    override fun remove(key: String) {
      prefs().edit().remove(key).apply()
    }
  }
}
