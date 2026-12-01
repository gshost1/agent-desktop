import AppKit
import SwiftUI

struct AcceptanceList: NSViewRepresentable {
    let label: String
    let key: String

    func makeCoordinator() -> Rows { Rows(key: key) }

    func makeNSView(context: Context) -> NSScrollView {
        let table = NSTableView()
        table.setAccessibilityLabel(label)
        table.setAccessibilityIdentifier(key)
        table.dataSource = context.coordinator
        table.delegate = context.coordinator
        table.rowHeight = 22
        table.headerView = nil
        table.addTableColumn(NSTableColumn(identifier: NSUserInterfaceItemIdentifier("row")))

        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.contentView.postsBoundsChangedNotifications = true
        NotificationCenter.default.addObserver(context.coordinator, selector: #selector(Rows.moved(_:)),
                                               name: NSView.boundsDidChangeNotification, object: scroll.contentView)
        FixtureState.shared.record([key: 0])
        return scroll
    }

    func updateNSView(_ nsView: NSScrollView, context: Context) {}

    final class Rows: NSObject, NSTableViewDataSource, NSTableViewDelegate {
        let key: String

        init(key: String) { self.key = key }

        func numberOfRows(in tableView: NSTableView) -> Int { 160 }

        func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
            let name = "\(key)-row-\(row + 1)"
            let button = NSButton(title: name, target: self, action: #selector(pressed(_:)))
            button.setAccessibilityLabel(name)
            return button
        }

        @objc func pressed(_ sender: NSButton) {
            FixtureState.shared.record(["lastRow": sender.title])
        }

        @objc func moved(_ notification: Notification) {
            guard let clip = notification.object as? NSClipView else { return }
            FixtureState.shared.record([key: max(0, Int(clip.bounds.origin.y))])
        }
    }
}
