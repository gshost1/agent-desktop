import AppKit
import ApplicationServices

func attr(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var result: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &result) == .success else { return nil }
    return result
}

func node(_ element: AXUIElement, _ name: String) -> AXUIElement? {
    guard let value = attr(element, name), CFGetTypeID(value) == AXUIElementGetTypeID() else { return nil }
    return unsafeDowncast(value, to: AXUIElement.self)
}

func descendants(_ root: AXUIElement, depth: Int = 0) -> [AXUIElement] {
    guard depth < 12 else { return [] }
    let children = attr(root, "AXChildren") as? [AXUIElement] ?? []
    return [root] + children.prefix(80).flatMap { descendants($0, depth: depth + 1) }
}

func verticalScrollOffsets(_ root: AXUIElement, depth: Int = 0) -> [Double] {
    guard depth < 12 else { return [] }
    let role = attr(root, "AXRole") as? String
    let offset = node(root, "AXVerticalScrollBar").flatMap { attr($0, "AXValue") as? NSNumber }
    let here = offset.map { [$0.doubleValue] } ?? []
    guard role != "AXTable", role != "AXOutline", role != "AXList", role != "AXRow" else { return here }
    let children = attr(root, "AXChildren") as? [AXUIElement] ?? []
    return here + children.prefix(80).flatMap { verticalScrollOffsets($0, depth: depth + 1) }
}

func apps(_ bundle: String) -> [NSRunningApplication] {
    NSRunningApplication.runningApplications(withBundleIdentifier: bundle)
}

func fail(_ detail: String) -> Never {
    FileHandle.standardError.write(Data((detail + "\n").utf8))
    exit(1)
}

func printJSON(_ result: [String: Any]) {
    do {
        let data = try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
        FileHandle.standardOutput.write(data + Data("\n".utf8))
    } catch {
        fail(error.localizedDescription)
    }
}

let args = Array(CommandLine.arguments.dropFirst())
guard let command = args.first else { fail("usage: ax-oracle trusted|front|running|pid|snapshot|close [bundle] [window]") }
if command == "trusted" {
    guard AXIsProcessTrusted() else { fail("Accessibility is off for the runner; grant terminal Accessibility in System Settings") }
    exit(0)
}
let point = CGEvent(source: nil)?.location ?? .zero
let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? ""
if command == "front" {
    printJSON(["frontmost": front, "pointer": [Double(point.x), Double(point.y)]])
    exit(0)
}
guard args.count >= 2 else { fail("missing bundle identifier") }
let bundle = args[1]
let running = apps(bundle)
if command == "running" { exit(running.isEmpty ? 1 : 0) }
if command == "close", running.isEmpty { exit(0) }
guard running.count == 1, let app = running.first else { fail("expected exactly one \(bundle) process, found \(running.count)") }
if command == "pid" {
    print(app.processIdentifier)
    exit(0)
}
let root = AXUIElementCreateApplication(app.processIdentifier)
let timeout = ProcessInfo.processInfo.environment["DESKREF_E2E_AX_TIMEOUT"].flatMap(Float.init) ?? 20
AXUIElementSetMessagingTimeout(root, timeout)
var windowValue: CFTypeRef?
let windowStatus = AXUIElementCopyAttributeValue(root, "AXWindows" as CFString, &windowValue)
guard windowStatus == .success || windowStatus == .noValue else {
    fail("AXWindows read failed for \(bundle): \(windowStatus.rawValue)")
}
let windows = windowValue as? [AXUIElement] ?? []
let title = args.count > 2 && !args[2].isEmpty ? args[2] : nil
let target = title.flatMap { title in windows.first { attr($0, "AXTitle") as? String == title } }
if command == "close" {
    guard title != nil else { fail("close requires an exact bench window title") }
    guard let target else { exit(0) }
    guard let button = node(target, "AXCloseButton"),
          AXUIElementPerformAction(button, "AXPress" as CFString) == .success else {
        fail("could not close exact bench window \(title ?? "")")
    }
    exit(0)
}
guard command == "snapshot" else { fail("unknown AX oracle command: \(command)") }
let window = title == nil ? (node(root, "AXFocusedWindow") ?? node(root, "AXMainWindow") ?? windows.first) : target
let field = args.count > 3 ? args[3] : nil
if field == "windowCount" || field == "windowTitle" {
    printJSON(["windowCount": windows.count,
               "windowTitle": window.flatMap { attr($0, "AXTitle") as? String } as Any? ?? NSNull()])
    exit(0)
}
let focused = node(root, "AXFocusedUIElement")
let missing = NSNull()
var result: [String: Any] = [
    "pid": app.processIdentifier,
    "windowCount": windows.count,
    "windowTitle": window.flatMap { attr($0, "AXTitle") as? String } as Any? ?? missing,
    "focusedRole": focused.flatMap { attr($0, "AXRole") as? String } as Any? ?? missing,
    "frontmost": front,
    "pointer": [Double(point.x), Double(point.y)]
]
if let window, bundle == "com.apple.finder", field == "scrollOffsets" {
    result["scrollOffsets"] = verticalScrollOffsets(window)
} else if let window {
    let nodes = descendants(window)
    result["sheetOpen"] = nodes.contains { attr($0, "AXRole") as? String == "AXSheet" }
    result["menuOpen"] = nodes.contains { attr($0, "AXRole") as? String == "AXMenu" }
    if bundle == "com.apple.TextEdit",
       let editor = nodes.first(where: { attr($0, "AXRole") as? String == "AXTextArea" }) {
        result["text"] = attr(editor, "AXValue") as? String ?? ""
        result["selection"] = attr(editor, "AXSelectedText") as? String ?? ""
    }
    if bundle == "com.apple.calculator" {
        let displays = nodes.compactMap { element -> String? in
            let role = attr(element, "AXRole") as? String
            guard role == "AXStaticText" || role == "AXTextField" else { return nil }
            let value = (attr(element, "AXValue") ?? attr(element, "AXTitle")) as? String ?? ""
            return value.range(of: #"^-?\d[\d,.]*$"#, options: .regularExpression) != nil ? value : nil
        }
        result["display"] = displays.first as Any? ?? missing
        result["displayCandidates"] = displays
    }
    if bundle == "com.apple.finder" {
        result["scrollOffsets"] = verticalScrollOffsets(window)
    }
}
printJSON(result)
