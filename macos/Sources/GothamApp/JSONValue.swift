import Foundation

/// Thread-safe, lossless JSON value used for Gotham's stdio worker protocol.
public enum JSONValue: Sendable, Equatable {
    case null
    case bool(Bool)
    case int(Int64)
    case double(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    public init(any raw: Any?) {
        guard let raw else {
            self = .null
            return
        }
        if raw is NSNull {
            self = .null
        } else if let num = raw as? NSNumber {
            if CFGetTypeID(num) == CFBooleanGetTypeID() {
                self = .bool(num.boolValue)
            } else {
                let objCType = String(cString: num.objCType)
                if objCType == "d" || objCType == "f" {
                    self = .double(num.doubleValue)
                } else {
                    self = .int(num.int64Value)
                }
            }
        } else if let s = raw as? String {
            self = .string(s)
        } else if let arr = raw as? [Any] {
            self = .array(arr.map(JSONValue.init(any:)))
        } else if let dict = raw as? [String: Any] {
            var out: [String: JSONValue] = [:]
            out.reserveCapacity(dict.count)
            for (k, v) in dict {
                out[k] = JSONValue(any: v)
            }
            self = .object(out)
        } else {
            self = .string(String(describing: raw))
        }
    }

    public var foundationObject: Any {
        switch self {
        case .null: return NSNull()
        case .bool(let b): return b
        case .int(let i): return i
        case .double(let d): return d
        case .string(let s): return s
        case .array(let arr): return arr.map(\.foundationObject)
        case .object(let dict): return dict.mapValues(\.foundationObject)
        }
    }

    public static func decode(_ data: Data) throws -> JSONValue {
        let obj = try JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed])
        return JSONValue(any: obj)
    }

    public static func decode(_ string: String) throws -> JSONValue {
        guard let data = string.data(using: .utf8) else {
            throw CocoaError(.fileReadInapplicableStringEncoding)
        }
        return try decode(data)
    }

    public func encoded(pretty: Bool = false) -> String {
        let opts: JSONSerialization.WritingOptions = pretty
            ? [.prettyPrinted, .sortedKeys, .fragmentsAllowed]
            : [.fragmentsAllowed]
        guard JSONSerialization.isValidJSONObject(foundationObject),
              let data = try? JSONSerialization.data(withJSONObject: foundationObject, options: opts),
              let str = String(data: data, encoding: .utf8)
        else {
            return displayString
        }
        return str
    }

    public subscript(key: String) -> JSONValue {
        if case .object(let dict) = self, let val = dict[key] {
            return val
        }
        return .null
    }

    public subscript(index: Int) -> JSONValue {
        if case .array(let arr) = self, index >= 0 && index < arr.count {
            return arr[index]
        }
        return .null
    }

    public var isNull: Bool {
        if case .null = self { return true }
        return false
    }

    public var stringValue: String? {
        if case .string(let s) = self { return s }
        return nil
    }

    public var boolValue: Bool? {
        if case .bool(let b) = self { return b }
        return nil
    }

    public var intValue: Int64? {
        switch self {
        case .int(let i): return i
        case .double(let d): return Int64(d)
        case .string(let s): return Int64(s)
        default: return nil
        }
    }

    public var uintValue: UInt64? {
        switch self {
        case .int(let i) where i >= 0: return UInt64(i)
        case .double(let d) where d >= 0: return UInt64(d)
        case .string(let s): return UInt64(s)
        default: return nil
        }
    }

    public var arrayValue: [JSONValue] {
        if case .array(let arr) = self { return arr }
        return []
    }

    public var objectValue: [String: JSONValue] {
        if case .object(let dict) = self { return dict }
        return [:]
    }

    /// Mirrors Blood's `display()` helper: strings unquoted, null empty, other values JSON-encoded.
    public var displayString: String {
        switch self {
        case .null: return ""
        case .bool(let b): return b ? "true" : "false"
        case .int(let i): return String(i)
        case .double(let d):
            if d.rounded() == d && abs(d) < 1e15 {
                return String(Int64(d))
            }
            return String(d)
        case .string(let s): return s
        case .array, .object:
            return (try? String(
                data: JSONSerialization.data(withJSONObject: foundationObject, options: []),
                encoding: .utf8
            )) ?? ""
        }
    }

    public func field(_ key: String) -> String {
        self[key].displayString
    }

    public func number(_ key: String) -> UInt64 {
        self[key].uintValue ?? 0
    }

    public func int(_ key: String) -> Int64 {
        self[key].intValue ?? 0
    }

    public func bool(_ key: String) -> Bool {
        let v = self[key]
        switch v {
        case .bool(let b): return b
        case .int(let i): return i != 0
        case .string(let s): return s == "true" || s == "1"
        default: return false
        }
    }

    public func rows(_ key: String) -> [JSONValue] {
        self[key].arrayValue
    }

    public func prettyField(_ key: String) -> String {
        let v = self[key]
        switch v {
        case .null: return ""
        case .string(let s):
            if let data = s.data(using: .utf8),
               let obj = try? JSONSerialization.jsonObject(with: data),
               JSONSerialization.isValidJSONObject(obj),
               let pretty = try? JSONSerialization.data(withJSONObject: obj, options: [.prettyPrinted, .sortedKeys]),
               let text = String(data: pretty, encoding: .utf8)
            {
                return text
            }
            return s
        case .array, .object:
            return v.encoded(pretty: true)
        default:
            return v.displayString
        }
    }
}

public func encodeRequestLine(api: String, input: [String: Any]?) throws -> Data {
    var payload: [String: Any] = ["api": api]
    if let input {
        payload["input"] = input
    }
    var data = try JSONSerialization.data(withJSONObject: payload, options: [])
    data.append(0x0A)
    return data
}
