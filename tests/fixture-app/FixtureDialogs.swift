import AppKit

final class FixtureDialogs: NSObject {
    static let shared = FixtureDialogs()
    private var window: NSWindow?
    private var menuCount = 0

    func sheet() {
        guard let parent = NSApp.keyWindow else { return }
        let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 300, height: 120),
                            styleMask: [.titled], backing: .buffered, defer: false)
        panel.title = "E2E Sheet"
        let ok = NSButton(title: "OK", target: self, action: #selector(finishSheet(_:)))
        ok.keyEquivalent = "\r"
        let cancel = NSButton(title: "Cancel", target: self, action: #selector(finishSheet(_:)))
        cancel.keyEquivalent = "\u{1b}"
        panel.contentView = NSStackView(views: [NSTextField(labelWithString: "E2E sheet body"), ok, cancel])
        FixtureState.shared.record(["sheet": panel.title, "sheetResult": "open"])
        parent.beginSheet(panel)
    }

    @objc private func finishSheet(_ sender: NSButton) {
        guard let sheet = sender.window, let parent = sheet.sheetParent else { return }
        parent.endSheet(sheet)
        sheet.orderOut(nil)
        FixtureState.shared.record(["sheet": "", "sheetResult": sender.title])
    }

    func alert() {
        let alert = NSAlert()
        alert.messageText = "E2E Alert"
        alert.informativeText = "E2E alert body"
        alert.addButton(withTitle: "OK")
        alert.addButton(withTitle: "Cancel")
        FixtureState.shared.record(["alert": alert.messageText, "alertResult": "open"])
        DispatchQueue.main.async {
            let response = alert.runModal()
            FixtureState.shared.record(["alert": "", "alertResult": response == .alertFirstButtonReturn ? "OK" : "Cancel"])
        }
    }

    func secondaryWindow() {
        if window == nil {
            let created = NSWindow(contentRect: NSRect(x: 110, y: 100, width: 260, height: 130),
                                   styleMask: [.titled, .closable], backing: .buffered, defer: false)
            created.title = "E2E Second Window"
            created.isReleasedWhenClosed = false
            created.contentView = NSTextField(labelWithString: "E2E second window body")
            window = created
        }
        window?.makeKeyAndOrderFront(nil)
        FixtureState.shared.record(["window": "E2E Second Window"])
    }

    func installMenu() {
        guard let file = NSApp.mainMenu?.items.first(where: { $0.title == "File" })?.submenu,
              file.item(withTitle: "Fixture Actions") == nil else { return }
        let parent = NSMenuItem(title: "Fixture Actions", action: nil, keyEquivalent: "")
        let children = NSMenu(title: "Fixture Actions")
        let mark = NSMenuItem(title: "Mark Fixture", action: #selector(mark(_:)), keyEquivalent: "")
        mark.target = self
        children.addItem(mark)
        parent.submenu = children
        file.addItem(parent)
    }

    @objc private func mark(_ sender: NSMenuItem) {
        menuCount += 1
        FixtureState.shared.record(["menuCount": menuCount])
    }
}
