import AppKit
import SwiftUI

final class FixtureState {
    static let shared = FixtureState()
    static let path = ProcessInfo.processInfo.environment["DESKREF_E2E_STATE"]
    private var state: [String: Any] = [:]
    private var last: Data?

    func record(_ values: [String: Any]) {
        guard let path = Self.path else { return }
        state.merge(values) { _, new in new }
        do {
            let data = try JSONSerialization.data(withJSONObject: state, options: [.sortedKeys])
            guard data != last else { return }
            try data.write(to: URL(fileURLWithPath: path), options: .atomic)
            last = data
        } catch {
            NSLog("fixture state write failed: %@", error.localizedDescription)
        }
    }
}

struct FixtureTracking: ViewModifier {
    let values: Data

    init(_ state: [String: Any]) {
        values = (try? JSONSerialization.data(withJSONObject: state, options: [.sortedKeys])) ?? Data()
    }

    func body(content: Content) -> some View {
        content.onAppear { write(values) }.onChange(of: values) { write($0) }
    }

    private func write(_ data: Data) {
        guard let fields = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else { return }
        FixtureState.shared.record(fields)
    }
}
