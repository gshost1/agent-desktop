import AppKit
import SwiftUI

final class FixtureState {
    static let shared = FixtureState()
    static let path = ProcessInfo.processInfo.environment["DESKREF_E2E_STATE"]
    private let lock = NSLock()
    private let writer = DispatchQueue(label: "com.agentdesktop.fixture.state")
    private var state: [String: Any] = [:]
    private var revision = 0
    private var last: Data?

    func record(_ values: [String: Any]) {
        guard let path = Self.path else { return }
        lock.lock()
        var changed = false
        for (key, value) in values {
            if let previous = state[key] as? NSObject, previous.isEqual(value) { continue }
            state[key] = value
            changed = true
        }
        guard changed else { lock.unlock(); return }
        revision += 1
        let submitted = revision
        lock.unlock()
        writer.asyncAfter(deadline: .now() + .milliseconds(100)) {
            self.flush(path, revision: submitted)
        }
    }

    func recordScroll(_ key: String, _ offset: CGFloat) {
        record([key: max(0, Int(offset.rounded()))])
    }

    private func flush(_ path: String, revision submitted: Int) {
        lock.lock()
        guard submitted == revision else { lock.unlock(); return }
        let snapshot = state
        lock.unlock()
        do {
            let data = try JSONSerialization.data(withJSONObject: snapshot, options: [.sortedKeys])
            guard data != last else { return }
            try data.write(to: URL(fileURLWithPath: path), options: .atomic)
            last = data
        } catch {
            NSLog("fixture state write failed: %@", error.localizedDescription)
        }
    }
}

struct FixtureTracking: ViewModifier {
    let values: NSDictionary

    init(_ state: [String: Any]) {
        values = FixtureState.path == nil ? NSDictionary() : NSDictionary(dictionary: state)
    }

    func body(content: Content) -> some View {
        content.onAppear { record(values) }.onChange(of: values) { record($0) }
    }

    private func record(_ values: NSDictionary) {
        guard let fields = values as? [String: Any] else { return }
        FixtureState.shared.record(fields)
    }
}
