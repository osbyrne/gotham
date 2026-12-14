import Foundation
internal import NitroModules

final class HybridMealCamera: HybridMealCameraSpec {
  static func captureMealPhoto() throws -> any Promise<String> {
    .resolved(with: "{\"cancelled\":true}")
  }
  static func pickMealPhoto() throws -> any Promise<String> {
    .resolved(with: "{\"cancelled\":true}")
  }
  static func readPhotoBase64(filePath: String) throws -> any Promise<String> {
    .resolved(with: "")
  }
  static func readPhotoBytes(filePath: String) throws -> any Promise<ArrayBuffer> {
    .resolved(with: try ArrayBuffer.allocate(size: 0))
  }
  static func deleteLocalPhoto(filePath: String) throws {}
}
