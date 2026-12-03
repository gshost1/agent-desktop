import AppKit
import ApplicationServices
import Darwin

let started = DispatchTime.now().uptimeNanoseconds
let missing = NSNull()

func printJSON(_ fields: [String: Any]) {
    var fields = fields
    fields["readMs"] = Double(DispatchTime.now().uptimeNanoseconds - started) / 1_000_000
    do {
        let data = try JSONSerialization.data(withJSONObject: fields, options: [.sortedKeys])
        FileHandle.standardOutput.write(data + Data("\n".utf8))
    } catch {
        FileHandle.standardError.write(Data("\(error)\n".utf8))
        exit(1)
    }
}

func fail(_ detail: String) -> Never {
    printJSON(["error": detail])
    FileHandle.standardError.write(Data((detail + "\n").utf8))
    exit(1)
}

func check(_ status: AXError, _ label: String) {
    switch status {
    case .success, .noValue, .attributeUnsupported, .notImplemented: break
    default: fail("\(label) failed: \(status.rawValue)")
    }
}

func attributes(_ element: AXUIElement, _ names: [String]) -> [String: AnyObject] {
    var result: [String: AnyObject] = [:]
    if names.count == 1, let name = names.first {
        var value: CFTypeRef?
        check(AXUIElementCopyAttributeValue(element, name as CFString, &value), "\(name) read")
        result[name] = value
    } else {
        var values: CFArray?
        check(AXUIElementCopyMultipleAttributeValues(element, names as CFArray, [], &values),
              "\(names.joined(separator: ", ")) read")
        for (name, value) in zip(names, values as? [AnyObject] ?? []) {
            if CFGetTypeID(value) == AXValueGetTypeID() {
                let axValue = unsafeDowncast(value, to: AXValue.self)
                if AXValueGetType(axValue) == .axError {
                    var error = AXError.success
                    if AXValueGetValue(axValue, .axError, &error) { check(error, "\(name) read") }
                    continue
                }
            }
            if !(value is NSNull) { result[name] = value }
        }
    }
    return result
}

func node(_ value: AnyObject?) -> AXUIElement? {
    guard let value, CFGetTypeID(value) == AXUIElementGetTypeID() else { return nil }
    return unsafeDowncast(value, to: AXUIElement.self)
}

func apps(_ bundle: String) -> [NSRunningApplication] {
    NSRunningApplication.runningApplications(withBundleIdentifier: bundle).filter { !$0.isTerminated }
}

func identity(_ app: NSRunningApplication) -> [String: Any] {
    ["pid": app.processIdentifier, "path": app.executableURL?.path as Any? ?? missing,
     "launchedAt": app.launchDate?.timeIntervalSince1970 as Any? ?? missing]
}

func exactWindow(_ root: AXUIElement, _ title: String) -> AXUIElement? {
    let windows = attributes(root, ["AXWindows"])["AXWindows"] as? [AXUIElement] ?? []
    return windows.first { attributes($0, ["AXTitle"])["AXTitle"] as? String == title }
}

struct Walk {
    private(set) var cap: String?
    private var visited = 0

    mutating func visit(_ element: AXUIElement, depth: Int = 0, path: String = "",
                        inspect: (AXUIElement, String) -> (found: Bool, descend: Bool)) -> Bool {
        guard visited < 2_000 else { cap = "nodeLimit"; return false }
        visited += 1
        let decision = inspect(element, path)
        if decision.found { return true }
        guard decision.descend else { return false }
        var count: CFIndex = 0
        check(AXUIElementGetAttributeValueCount(element, "AXChildren" as CFString, &count), "AXChildren count")
        guard count > 0 else { return false }
        guard depth < 8 else { cap = "depthLimit"; return false }
        var offset = 0
        while offset < count {
            let length = min(32, count - offset, 2_000 - visited)
            guard length > 0 else { cap = "nodeLimit"; return false }
            var values: CFArray?
            check(AXUIElementCopyAttributeValues(element, "AXChildren" as CFString, offset, length, &values),
                  "AXChildren read")
            guard let children = values as? [AXUIElement], !children.isEmpty else { break }
            for (index, child) in children.enumerated() {
                let childIndex = offset + index
                let childPath = path.isEmpty ? "\(childIndex)" : "\(path)/\(childIndex)"
                if visit(child, depth: depth + 1, path: childPath, inspect: inspect) { return true }
                if cap == "nodeLimit" { return false }
            }
            offset += children.count
        }
        return false
    }
}


func oracleValue(_ value: AnyObject?) -> Any {
    value ?? missing
}

func pointValue(_ value: AnyObject?) -> CGPoint? {
    guard let value, CFGetTypeID(value) == AXValueGetTypeID() else { return nil }
    let axValue = unsafeDowncast(value, to: AXValue.self)
    guard AXValueGetType(axValue) == .cgPoint else { return nil }
    var point = CGPoint.zero
    guard AXValueGetValue(axValue, .cgPoint, &point) else { return nil }
    return point
}

func sizeValue(_ value: AnyObject?) -> CGSize? {
    guard let value, CFGetTypeID(value) == AXValueGetTypeID() else { return nil }
    let axValue = unsafeDowncast(value, to: AXValue.self)
    guard AXValueGetType(axValue) == .cgSize else { return nil }
    var size = CGSize.zero
    guard AXValueGetValue(axValue, .cgSize, &size) else { return nil }
    return size
}
func readTree(_ keys: Set<String>, _ window: AXUIElement, _ result: inout [String: Any]) {
    let wanted = keys.intersection(["text", "selection", "display", "sheetOpen", "scrollOffsets"])
    guard !wanted.isEmpty else { return }
    var remaining = wanted
    if remaining.contains("sheetOpen"),
       let sheets = attributes(window, ["AXSheets"])["AXSheets"] as? [AXUIElement] {
        result["sheetOpen"] = !sheets.isEmpty
        remaining.remove("sheetOpen")
    }
    guard !remaining.isEmpty else { return }
    var offsets: [[String: Any]] = []
    var walk = Walk()
    _ = walk.visit(window) { element, path in
        let names = wanted.contains("scrollOffsets") ? ["AXRole", "AXVerticalScrollBar"] : ["AXRole"]
        let values = attributes(element, names)
        let role = values["AXRole"] as? String
        if remaining.contains("sheetOpen"), role == "AXSheet" {
            result["sheetOpen"] = true
            remaining.remove("sheetOpen")
        }
        if role == "AXTextArea" {
            let fields = remaining.intersection(["text", "selection"])
            if !fields.isEmpty {
                let names = fields.map { $0 == "text" ? "AXValue" : "AXSelectedText" }
                let values = attributes(element, names)
                for key in fields { result[key] = values[key == "text" ? "AXValue" : "AXSelectedText"] as? String ?? "" }
                remaining.subtract(fields)
            }
        }
        if remaining.contains("display"), role == "AXStaticText" || role == "AXTextField" {
            let values = attributes(element, ["AXValue", "AXTitle"])
            let display = (values["AXValue"] ?? values["AXTitle"]) as? String ?? ""
            if display.range(of: #"^-?\d[\d,.]*$"#, options: .regularExpression) != nil {
                result["display"] = display
                remaining.remove("display")
            }
        }
        if wanted.contains("scrollOffsets"),
           let scrollbar = node(values["AXVerticalScrollBar"]),
           let value = attributes(scrollbar, ["AXValue"])["AXValue"] as? NSNumber {
            var entry: [String: Any] = ["path": path, "offset": value.doubleValue]
            let owner = attributes(element, ["AXIdentifier", "AXDescription", "AXPosition", "AXSize"])
            entry["identifier"] = oracleValue(owner["AXIdentifier"])
            entry["description"] = oracleValue(owner["AXDescription"])
            if let role { entry["role"] = role }
            if let position = pointValue(owner["AXPosition"]) {
                entry["x"] = Double(position.x)
                entry["y"] = Double(position.y)
            }
            if let size = sizeValue(owner["AXSize"]) {
                entry["width"] = Double(size.width)
                entry["height"] = Double(size.height)
            }
            offsets.append(entry)
        }
        let rowContent = ["AXTable", "AXOutline", "AXList", "AXRow", "AXCollection"].contains(role ?? "")
        return (remaining.isEmpty, !rowContent)
    }
    if let cap = walk.cap, !remaining.isEmpty {
        result["traversalLimit"] = cap
        return
    }
    if wanted.contains("scrollOffsets") { result["scrollOffsets"] = offsets }
    if remaining.contains("sheetOpen") { result["sheetOpen"] = false }
}

let args = Array(CommandLine.arguments.dropFirst())
guard let command = args.first else { fail("missing AX oracle command") }
if command == "trusted" {
    guard AXIsProcessTrusted() else { fail("Accessibility is off for the runner; grant terminal Accessibility in System Settings") }
    exit(0)
}

if command == "front" {
    guard args.count > 1, Set(args.dropFirst()).isSubset(of: ["frontmost", "pointer"]) else {
        fail("usage: ax-oracle front <frontmost|pointer>...")
    }
    var result: [String: Any] = [:]
    if args.contains("frontmost") { result["frontmost"] = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "" }
    if args.contains("pointer"), let point = CGEvent(source: nil)?.location {
        result["pointer"] = [Double(point.x), Double(point.y)]
    }
    printJSON(result)
    exit(0)
}

guard args.count >= 2 else { fail("missing bundle identifier") }
let bundle = args[1]
let running = apps(bundle)
if command == "processes" {
    printJSON(["processes": running.map(identity)])
    exit(0)
}
if command == "terminate" {
    guard args.count == 5, let pid = Int32(args[2]), let launchedAt = Double(args[4]) else {
        fail("usage: ax-oracle terminate <bundle> <pid> <executable> <launch-time>")
    }
    guard let app = running.first(where: {
        $0.processIdentifier == pid && $0.executableURL?.path == args[3] &&
        $0.launchDate?.timeIntervalSince1970 == launchedAt
    }) else { exit(0) }
    guard kill(app.processIdentifier, SIGTERM) == 0 || errno == ESRCH else {
        fail("could not terminate owned fixture pid \(pid): \(String(cString: strerror(errno)))")
    }
    exit(0)
}
if command == "running" { exit(running.isEmpty ? 1 : 0) }
if command == "close", running.isEmpty { exit(0) }
guard running.count == 1, let app = running.first else { fail("expected exactly one \(bundle) process, found \(running.map(identity))") }
if command == "pid" {
    print(app.processIdentifier)
    exit(0)
}

let root = AXUIElementCreateApplication(app.processIdentifier)
let timeout = ProcessInfo.processInfo.environment["DESKREF_E2E_AX_TIMEOUT"].flatMap(Float.init) ?? 20
AXUIElementSetMessagingTimeout(root, timeout)
let title = args.count > 2 && !args[2].isEmpty ? args[2] : nil
if command == "close" {
    guard let title else { fail("close requires an exact bench window title") }
    guard let window = exactWindow(root, title) else { exit(0) }
    if let button = node(attributes(window, ["AXCloseButton"])["AXCloseButton"]) {
        let status = AXUIElementPerformAction(button, "AXPress" as CFString)
        if status == .success { exit(0) }
        check(status, "close \(title)")
    }
    fail("could not close exact bench window \(title)")
}

let keys = Set(args.dropFirst(3))
let windowKeys: Set<String> = ["windowTitle", "text", "selection", "display", "scrollOffsets", "sheetOpen"]
guard command == "snapshot", !keys.isEmpty,
      keys.isSubset(of: windowKeys.union(["windowCount", "focusedRole", "frontmost", "menuOpen"])) else {
    fail("usage: ax-oracle snapshot <bundle> <window-or-empty> <key>...")
}
var result = Dictionary(uniqueKeysWithValues: keys.map { ($0, missing as Any) })
let needsWindow = !keys.isDisjoint(with: windowKeys)
var rootNames: [String] = []
if keys.contains("windowCount") || (needsWindow && title != nil) { rootNames.append("AXWindows") }
if needsWindow && title == nil { rootNames += ["AXFocusedWindow", "AXMainWindow"] }
if keys.contains("focusedRole") || keys.contains("menuOpen") { rootNames.append("AXFocusedUIElement") }
if keys.contains("menuOpen") { rootNames.append("AXMenuBar") }
let rootValues = rootNames.isEmpty ? [:] : attributes(root, rootNames)
if keys.contains("windowCount") { result["windowCount"] = (rootValues["AXWindows"] as? [AXUIElement] ?? []).count }
if keys.contains("frontmost") { result["frontmost"] = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "" }
if keys.contains("focusedRole") || keys.contains("menuOpen") {
    let role = node(rootValues["AXFocusedUIElement"]).flatMap { attributes($0, ["AXRole"])["AXRole"] as? String }
    if keys.contains("focusedRole") { result["focusedRole"] = role as Any? ?? missing }
    if keys.contains("menuOpen") {
        let selected = node(rootValues["AXMenuBar"]).flatMap {
            attributes($0, ["AXSelectedChildren"])["AXSelectedChildren"] as? [AXUIElement]
        } ?? []
        result["menuOpen"] = role == "AXMenu" || role == "AXMenuItem" || !selected.isEmpty
    }
}
if needsWindow {
    var window: AXUIElement?
    if let title {
        window = (rootValues["AXWindows"] as? [AXUIElement] ?? []).first {
            attributes($0, ["AXTitle"])["AXTitle"] as? String == title
        }
        if window != nil && keys.contains("windowTitle") { result["windowTitle"] = title }
    } else {
        window = node(rootValues["AXFocusedWindow"]) ?? node(rootValues["AXMainWindow"])
        if window == nil {
            let windows = (rootValues["AXWindows"] ?? attributes(root, ["AXWindows"])["AXWindows"]) as? [AXUIElement]
            window = windows?.first
        }
        if let window, keys.contains("windowTitle") {
            result["windowTitle"] = attributes(window, ["AXTitle"])["AXTitle"] ?? missing
        }
    }
    if let window { readTree(keys, window, &result) }
}
printJSON(result)
