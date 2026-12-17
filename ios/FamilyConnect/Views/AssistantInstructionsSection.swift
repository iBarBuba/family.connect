//
//  AssistantInstructionsSection.swift
//  FamilyConnect
//
//  The owner's instructions for the family's assistant, and what a member
//  sees of them and of the family's facts (docs/protocol.md, "The family's
//  own assistant", #166).
//
//  The instructions are the owner's own words to the assistant — its tone,
//  what it is for in this family, what it should not do — and they go with
//  every question asked in the family. Every member reads them, because
//  they shape every answer; only the owner writes them.
//
//  Saved like the greeting's places (GreetingPlacesSection): when the field
//  is left, when the screen goes, or with Save — which is there because
//  Return in a field of paragraphs makes a new line rather than finishing.
//  The text goes WHOLE: `""` clears it.
//

import SwiftUI

struct AssistantInstructionsSection: View {
    /// The instructions as the server last answered them.
    let stored: String
    /// A write — this one or another switch's — is in flight.
    let isSaving: Bool
    /// Send this text (already as the server will keep it).
    var onSave: (String) -> Void

    @State private var draft: String
    /// The text most recently handed to `onSave`, while that write is in
    /// flight — so Save followed by the focus leaving does not send it twice.
    @State private var sending: String?
    @FocusState private var focused: Bool

    init(stored: String, isSaving: Bool, onSave: @escaping (String) -> Void) {
        self.stored = stored
        self.isSaving = isSaving
        self.onSave = onSave
        _draft = State(initialValue: stored)
    }

    private var check: FamilyFacts.Check {
        FamilyFacts.check(draft, limit: FamilyFacts.maxInstructionsCharacters)
    }

    private var changed: Bool {
        FamilyFacts.canSaveInstructions(draft, stored: stored)
    }

    var body: some View {
        Section {
            TextField("How the assistant should answer in this family", text: $draft, axis: .vertical)
                .lineLimit(3...10)
                .focused($focused)
            HStack {
                CharacterCounter(text: draft, limit: FamilyFacts.maxInstructionsCharacters)
                    .font(.caption)
                Spacer()
                if changed {
                    Button("Save") { commit() }
                        .disabled(isSaving)
                }
            }
            switch check {
            case .tooLong:
                Text("Instructions can be at most 2,000 characters.")
                    .font(.callout)
                    .foregroundStyle(.red)
            case .controlCharacter:
                Text("This text has a character in it that can't be saved.")
                    .font(.callout)
                    .foregroundStyle(.red)
            case .empty, .fits:
                EmptyView()
            }
            caption
        } header: {
            Text("Instructions for the assistant")
        } footer: {
            footer
        }
        .onChange(of: stored) { _, kept in
            sending = nil
            // The server's spelling, once nobody is typing in the field.
            if !focused { draft = kept }
        }
        .onChange(of: isSaving) { _, saving in
            // A write that failed leaves `stored` alone; without this the
            // same text could never be retried.
            if !saving { sending = nil }
        }
        .onChange(of: focused) { _, now in
            if !now { commit() }
        }
        .onDisappear { commit() }
    }

    private var explanation: String {
        String(localized: "What the assistant should be in this family — its tone, what it is for, what it should not do. They go with every question asked in this family, and everyone in the family can read them.")
    }

    /// The Mac's spelling — a caption inside the section, as the switches
    /// around it explain themselves there.
    @ViewBuilder
    private var caption: some View {
        #if os(macOS)
        Text(explanation)
            .font(.caption)
            .foregroundStyle(.secondary)
        #endif
    }

    /// The phone's — a section footer.
    @ViewBuilder
    private var footer: some View {
        #if os(iOS)
        Text(explanation)
        #endif
    }

    /// Send the text if it differs from what the server holds and can be
    /// kept; otherwise leave the field as it is, so a refusal said in red
    /// stays beside the words it is about.
    private func commit() {
        guard FamilyFacts.canSaveInstructions(draft, stored: stored) else { return }
        let text = FamilyFacts.normalize(draft)
        guard text != sending else { return }
        sending = text
        onSave(text)
    }
}

/// What a MEMBER sees of the family's own assistant: the owner's
/// instructions, read-only, and — on the phone — the way to the family's
/// facts. The owner sees both in their own settings instead
/// (FamilyAssistantSettings). The Mac's Family window has its own facts
/// section, for everyone, so the link here is the phone's alone.
struct FamilyAssistantMemberSection: View {
    let family: FamilyDTO

    private var writtenBy: String {
        String(localized: "Written by the family owner. They go with every question asked in this family.")
    }

    var body: some View {
        if AppSettings.assistantInstructions, !family.aiInstructions.isEmpty {
            Section {
                Text(verbatim: family.aiInstructions)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                // The Mac explains itself inside the section, the phone in
                // its footer — FamilyAssistantSettings' two idioms.
                #if os(macOS)
                Text(writtenBy)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                #endif
            } header: {
                Text("Instructions for the assistant")
            } footer: {
                #if os(iOS)
                Text(writtenBy)
                #endif
            }
        }
        #if os(iOS)
        if AppSettings.assistantFacts {
            Section {
                NavigationLink {
                    FamilyFactsView()
                } label: {
                    Label("Family Facts", systemImage: "lightbulb")
                }
            } footer: {
                Text("Things the family saved for the assistant to know.")
            }
        }
        #endif
    }
}
