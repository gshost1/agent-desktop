import AppKit
import SwiftUI

struct FixtureAcceptance: View {
    @State private var anchor = ""
    @State private var firstCount = 0
    @State private var secondCount = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack {
                Button("E2E Sheet") { FixtureDialogs.shared.sheet() }
                    .accessibilityLabel("open-e2e-sheet")
                Button("E2E Alert") { FixtureDialogs.shared.alert() }
                    .accessibilityLabel("open-e2e-alert")
                AcceptanceRightClick().frame(width: 100, height: 24)
                Button("Open E2E Window") { FixtureDialogs.shared.secondaryWindow() }
                    .accessibilityLabel("open-e2e-window")
                Button("Quoted") { }.accessibilityLabel("Name \"in quotes\" [e1]")
            }
            HStack(alignment: .top) {
                VStack(alignment: .leading) {
                    Text("First Fixture Group")
                    Button("E2E Choice") { anchor = "first"; firstCount += 1 }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel("First Fixture Group")
                VStack(alignment: .leading) {
                    Text("Second Fixture Group")
                    Button("E2E Choice") { anchor = "second"; secondCount += 1 }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel("Second Fixture Group")
                AcceptanceList(label: "Files", key: "files1").frame(width: 115, height: 100)
                AcceptanceList(label: "Files", key: "files2").frame(width: 115, height: 100)
                AcceptanceList(label: "Sidebar", key: "sidebar").frame(width: 135, height: 100)
            }
        }
        .modifier(FixtureTracking([
            "anchor": anchor, "firstCount": firstCount, "secondCount": secondCount
        ]))
    }
}

struct AcceptanceRightClick: NSViewRepresentable {
    func makeNSView(context: Context) -> AcceptanceRightButton {
        let button = AcceptanceRightButton(title: "Right Test", target: nil, action: nil)
        button.setAccessibilityLabel("e2e-right")
        return button
    }

    func updateNSView(_ nsView: AcceptanceRightButton, context: Context) {}
}

final class AcceptanceRightButton: NSButton {
    private var count = 0

    override func rightMouseDown(with event: NSEvent) {
        count += 1
        FixtureState.shared.record(["rightCount": count])
    }
}
