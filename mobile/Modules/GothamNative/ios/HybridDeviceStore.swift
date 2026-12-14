import Foundation
internal import NitroModules

final class HybridDeviceStore: HybridDeviceStoreSpec {
  static func getString(key: String) throws -> String {
    return UserDefaults.standard.string(forKey: "gotham.\(key)") ?? ""
  }

  static func setString(key: String, value: String) throws {
    UserDefaults.standard.set(value, forKey: "gotham.\(key)")
  }

  static func remove(key: String) throws {
    UserDefaults.standard.removeObject(forKey: "gotham.\(key)")
  }
}
