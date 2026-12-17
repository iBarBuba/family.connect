#if os(macOS)
import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// A focused field editor consumes Cmd+V before SwiftUI's paste command can
/// see it. Give the composer just the image-only case. The editor still owns
/// text insertion and replacement of the selection.
struct MacFocusedComposerImagePaste: NSViewRepresentable {
    let paste: () -> Void

    static func handles(_ pasteboard: NSPasteboard) -> Bool {
        let types = (pasteboard.types ?? []).compactMap { UTType($0.rawValue) }
        guard let type = ClipboardAttachment.chosenType(from: types), type.conforms(to: .image) else { return false }
        return !pasteboard.canReadObject(forClasses: [NSString.self])
            && !types.contains(where: { $0.conforms(to: .text) || $0.conforms(to: .rtf) || $0.conforms(to: .url) })
    }

    func makeNSView(context: Context) -> Observer { Observer() }

    func updateNSView(_ view: Observer, context: Context) {
        view.paste = paste
    }

    static func dismantleNSView(_ view: Observer, coordinator: ()) {
        view.stopObserving()
    }

    final class Observer: NSView {
        var paste: () -> Void = {}
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stopObserving()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                guard let self, let window, window.isKeyWindow, event.window === window,
                      window.firstResponder is NSTextView,
                      event.modifierFlags.intersection([.shift, .control, .option, .command]) == .command,
                      event.charactersIgnoringModifiers?.lowercased() == "v",
                      MacFocusedComposerImagePaste.handles(.general)
                else { return event }
                if !event.isARepeat { paste() }
                return nil
            }
        }

        func stopObserving() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }
    }
}
#endif
