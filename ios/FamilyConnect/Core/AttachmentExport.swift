//
//  AttachmentExport.swift
//  FamilyConnect
//
//  Saving an attachment on iPhone and iPad (#138): to Photos with
//  add-only access, or to Files through the system's document picker. The
//  rule for what may go where, and the name, is `AttachmentSaving`; this is
//  the part that touches the photo library and says how it went.
//
//  Shared by the message menu (ConversationView) and the viewer, which
//  report in different places — the composer's strip, the viewer's own
//  capsule — but must say the same words.
//

#if os(iOS)

import os
import Photos
import SwiftUI
import UIKit

enum AttachmentExport {

    /// How a save went, for the line that reports it.
    enum Outcome: Equatable, Sendable {
        case savedToPhotos
        case savedToFiles
        /// The bytes could not be fetched.
        case notDownloaded
        /// Add-only access to Photos was refused. The line offers Settings.
        case photosDenied
        case failed

        /// The words for it.
        var message: String {
            switch self {
            case .savedToPhotos: String(localized: "Saved to Photos")
            case .savedToFiles: String(localized: "Saved to Files")
            case .notDownloaded: String(localized: "Couldn't download that to save.")
            case .photosDenied:
                String(localized: "Family needs permission to add to your Photos. Turn it on in Settings.")
            case .failed: String(localized: "Couldn't save that. Try again.")
            }
        }

        var succeeded: Bool { self == .savedToPhotos || self == .savedToFiles }
    }

    /// Put the file at `url` in the photo library as a new photo or video.
    ///
    /// ADD-ONLY access, which is all saving needs and which the app already
    /// explains (`NSPhotoLibraryAddUsageDescription`): it never reads the
    /// library. A GIF is a silent MP4, so it goes in as a video.
    @MainActor
    static func saveToPhotos(fileAt url: URL, attachment: AttachmentDTO) async -> Outcome {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else { return .photosDenied }
        let type: PHAssetResourceType = attachment.isVideo ? .video : .photo
        let name = url.lastPathComponent
        do {
            try await PHPhotoLibrary.shared().performChanges {
                let options = PHAssetResourceCreationOptions()
                options.originalFilename = name
                PHAssetCreationRequest.forAsset().addResource(with: type, fileURL: url, options: options)
            }
            return .savedToPhotos
        } catch {
            AppLog.sync.info("Saving to Photos failed: \(String(describing: error))")
            return .failed
        }
    }
}

/// The system's "Save to Files" picker, exporting a COPY of one file — any
/// attachment, from the menu or the viewer (#138; recordings since #79).
/// The file stays where it is. `onExported` runs when the person picked a
/// place, so the save can be confirmed; a cancel says nothing.
struct FileExportPicker: UIViewControllerRepresentable {
    let url: URL
    var onExported: () -> Void = {}

    func makeCoordinator() -> Coordinator { Coordinator(onExported: onExported) }

    func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        let picker = UIDocumentPickerViewController(forExporting: [url], asCopy: true)
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ controller: UIDocumentPickerViewController, context: Context) {}

    final class Coordinator: NSObject, UIDocumentPickerDelegate {
        let onExported: () -> Void

        init(onExported: @escaping () -> Void) {
            self.onExported = onExported
        }

        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            if !urls.isEmpty { onExported() }
        }
    }
}

#endif
