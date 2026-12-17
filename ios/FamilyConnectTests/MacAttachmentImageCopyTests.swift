#if os(macOS)
import AppKit
import ImageIO
import Testing
import UniformTypeIdentifiers
@testable import FamilyConnect

@MainActor
struct MacAttachmentImageCopyTests {
    @Test func copiesSelectedFullImageWithOrientationAndAlphaWithoutRequests() async throws {
        let harness = Harness()
        defer { harness.cleanUp() }

        let firstID: Int64 = 11
        let selectedID: Int64 = 12
        harness.store.seed(try image(width: 35, height: 23), id: firstID, preview: false)
        harness.store.seed(try image(width: 12, height: 7), id: selectedID, preview: true)
        harness.store.seed(try image(width: 1_601, height: 43, orientation: 6), id: selectedID, preview: false)
        harness.store.purgeMemory()

        #expect(await MacAttachmentImageCopy.availability(id: selectedID, store: harness.store) == .still)
        #expect(await MacAttachmentImageCopy.copy(id: selectedID, store: harness.store, to: harness.pasteboard) == .copied)

        let png = try #require(harness.pasteboard.data(forType: .png))
        let bitmap = try #require(NSBitmapImageRep(data: png))
        #expect(bitmap.pixelsWide == 43)
        #expect(bitmap.pixelsHigh == 1_601)
        #expect(bitmap.hasAlpha)
        let alpha = try [100, 1_500].map { y in
            try #require(bitmap.colorAt(x: 21, y: y)).alphaComponent
        }
        #expect(alpha.contains { $0 == 0 })
        #expect(alpha.contains { abs($0 - 0.5) < 0.02 })
        #expect(NSImage(pasteboard: harness.pasteboard) != nil)
        #expect(StubURLProtocol.requests(host: harness.host).isEmpty)
    }

    @Test func previewOnlyKeepsClipboardAndMakesNoRequests() async throws {
        let harness = Harness()
        defer { harness.cleanUp() }
        harness.store.seed(try image(width: 12, height: 7), id: 21, preview: true)

        await harness.expectUnchanged(id: 21, availability: .unavailable, result: .unavailable)
        let version = harness.store.version(id: 21)
        harness.store.seed(try image(width: 90, height: 50), id: 21, preview: false)
        #expect(harness.store.version(id: 21) != version)
        #expect(await MacAttachmentImageCopy.availability(id: 21, store: harness.store) == .still)
        #expect(StubURLProtocol.requests(host: harness.host).isEmpty)
    }

    @Test func evictedFullImageKeepsClipboardEvenWithHotDecodedImage() async throws {
        let harness = Harness()
        defer { harness.cleanUp() }
        harness.store.seed(try image(width: 35, height: 23), id: 31, preview: false)
        #expect(await MacAttachmentImageCopy.availability(id: 31, store: harness.store) == .still)
        try FileManager.default.removeItem(at: harness.store.originalURL(id: 31))
        #expect(harness.store.image(id: 31, preview: false) != nil)

        await harness.expectUnchanged(id: 31, availability: .unavailable, result: .unavailable)
    }

    @Test func unreadableFullImageKeepsClipboardAndMakesNoRequests() async throws {
        let harness = Harness()
        defer { harness.cleanUp() }
        try Data("invalid image bytes".utf8).write(to: harness.store.originalURL(id: 41))

        await harness.expectUnchanged(id: 41, availability: .unavailable, result: .unavailable)
    }

    @Test func animatedPhotoContainersAreIneligibleAndStillPagesRemainCopyable() async throws {
        let harness = Harness()
        defer { harness.cleanUp() }

        try StickerFixtures.animatedGIF.write(to: harness.store.originalURL(id: 51))
        try StickerFixtures.animatedPNG.write(to: harness.store.originalURL(id: 52))
        harness.store.seed(try image(width: 71, height: 39), id: 53, preview: false)

        await harness.expectUnchanged(id: 51, availability: .animated, result: .animated)
        #expect(await MacAttachmentImageCopy.availability(id: 53, store: harness.store) == .still)
        await harness.expectUnchanged(id: 52, availability: .animated, result: .animated)
        #expect(await MacAttachmentImageCopy.copy(id: 53, store: harness.store, to: harness.pasteboard) == .copied)
        #expect(NSBitmapImageRep(data: try #require(harness.pasteboard.data(forType: .png)))?.pixelsWide == 71)
        #expect(StubURLProtocol.requests(host: harness.host).isEmpty)
    }

    @Test func focusedPasteOnlyClaimsImageWithoutText() throws {
        let harness = Harness()
        defer { harness.cleanUp() }
        let board = harness.pasteboard
        let png = try image(width: 31, height: 29)

        #expect(!MacFocusedComposerImagePaste.handles(board))
        #expect(board.setString("replace selected text", forType: .string))
        #expect(!MacFocusedComposerImagePaste.handles(board))
        #expect(board.setData(png, forType: .png))
        #expect(!MacFocusedComposerImagePaste.handles(board))
        board.clearContents()
        #expect(board.setData(png, forType: .png))
        #expect(MacFocusedComposerImagePaste.handles(board))
        #expect(ClipboardAttachment.action(for: .attachment, composerIsBusy: true) == .busy)
        #expect(ClipboardAttachment.action(for: .attachment, composerIsBusy: false) == .attach)
    }

    @Test func nativeCopyResponderStaysInTheViewerWindowAndLeavesTextAlone() {
        let window = TestViewerWindow(
            contentRect: NSRect(x: 0, y: 0, width: 360, height: 260),
            styleMask: [.titled], backing: .buffered, defer: true)
        let original = NSResponder()
        window.nextResponder = original
        let root = NSView(frame: window.frame)
        window.contentView = root
        let observer = MacViewerCopyShortcut.Observer()
        root.addSubview(observer)
        defer { observer.detach() }

        var copies = 0
        observer.responder.menuEnabled = true
        observer.responder.copyImage = { copies += 1 }
        let action = NSMenuItem(title: "Copy", action: #selector(MacViewerCopyShortcut.CopyResponder.copy(_:)),
                                keyEquivalent: "c")
        let button = NSButton(title: "Toolbar", target: nil, action: nil)
        root.addSubview(button)
        #expect(window.makeFirstResponder(button))
        #expect(window.nextResponder === observer.responder)
        #expect(observer.responder.validateUserInterfaceItem(action))
        #expect(window.tryToPerform(#selector(MacViewerCopyShortcut.CopyResponder.copy(_:)), with: action))
        #expect(copies == 1)

        let text = NSTextView(frame: NSRect(x: 0, y: 0, width: 120, height: 30))
        root.addSubview(text)
        #expect(window.makeFirstResponder(text))
        #expect(!observer.responder.validateUserInterfaceItem(action))
        observer.responder.copy(action)
        #expect(copies == 1)

        window.viewerIsKey = false
        #expect(!observer.responder.validateUserInterfaceItem(action))
        observer.detach()
        #expect(window.nextResponder === original)
    }

    private final class TestViewerWindow: NSWindow {
        var viewerIsKey = true
        override var isKeyWindow: Bool { viewerIsKey }
    }

    private func image(width: Int, height: Int, orientation: Int = 1) throws -> Data {
        let context = try #require(CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.clear(CGRect(x: 0, y: 0, width: width, height: height))
        context.setFillColor(red: 1, green: 0, blue: 0, alpha: 0.5)
        context.fill(CGRect(x: 0, y: 0, width: width / 2, height: height))
        let bitmap = try #require(context.makeImage())
        let bytes = NSMutableData()
        let destination = try #require(CGImageDestinationCreateWithData(bytes, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(destination, bitmap, [kCGImagePropertyOrientation: orientation] as CFDictionary)
        try #require(CGImageDestinationFinalize(destination))
        return bytes as Data
    }

    @MainActor
    private struct Harness {
        let host = "mac-image-copy-\(UUID().uuidString.lowercased()).test"
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let pasteboard = NSPasteboard(name: .init("FamilyConnect.MacAttachmentImageCopyTests.\(UUID())"))
        let store: AttachmentStore

        init() {
            StubURLProtocol.register(host: host) { _ in .empty(404) }
            let api = APIClient(serverURL: URL(string: "https://\(host)"), session: StubURLProtocol.makeSession())
            store = AttachmentStore(api: api, directory: directory)
        }

        func cleanUp() {
            StubURLProtocol.unregister(host: host)
            pasteboard.releaseGlobally()
            try? FileManager.default.removeItem(at: directory)
        }

        func expectUnchanged(
            id: Int64, availability: MacAttachmentImageCopy.Availability,
            result: MacAttachmentImageCopy.Result
        ) async {
            pasteboard.clearContents()
            #expect(pasteboard.setString("previous clipboard contents", forType: .string))
            let changeCount = pasteboard.changeCount

            #expect(await MacAttachmentImageCopy.availability(id: id, store: store) == availability)
            #expect(await MacAttachmentImageCopy.copy(id: id, store: store, to: pasteboard) == result)

            #expect(pasteboard.changeCount == changeCount)
            #expect(pasteboard.string(forType: .string) == "previous clipboard contents")
            #expect(pasteboard.data(forType: .png) == nil)
            #expect(StubURLProtocol.requests(host: host).isEmpty)
        }
    }
}
#endif
