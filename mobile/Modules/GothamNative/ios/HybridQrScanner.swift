import Foundation
internal import NitroModules

final class HybridQrScanner: HybridQrScannerSpec {
  static func scanQrCode() throws -> any Promise<String> {
    .resolved(with: "{\"cancelled\":true}")
  }
}
