using FamilyConnect.Core;
using FamilyConnect.Core.Protocol;

namespace FamilyConnect.App.Logic;

/// <summary>
/// The family's facts (docs/protocol.md, "The family's own assistant"): the list, the add and the removes, each answering
/// what the server said. Facts take no frame, so whoever shows them reads them again — on every opening and after every
/// change — and nothing here caches them.
/// </summary>
public sealed class FactsModel(ApiClient api)
{
    /// <summary>Every fact, oldest first.</summary>
    public async Task<(IReadOnlyList<AssistantFactDto> Facts, ApiError? Error)> ListAsync(CancellationToken ct = default)
    {
        var answer = await api.AssistantFacts(ct).ConfigureAwait(false);
        return answer is { Ok: true, Value: { } read }
            ? (read.Facts ?? [], null)
            : ([], answer.Error ?? ApiError.Transport("no answer"));
    }

    /// <summary>
    /// Save a fact, normalised as the server will keep it. One the server would refuse is never sent: it is answered here
    /// as the <c>validation</c> the server would have answered.
    /// </summary>
    public async Task<(AssistantFactDto? Fact, ApiError? Error)> AddAsync(string raw, CancellationToken ct = default)
    {
        if (!FamilyFacts.CanAdd(raw))
        {
            return (null, new ApiError(ErrorCodes.Validation, "not sent: the server would refuse it", 400));
        }
        var answer = await api.AddAssistantFact(FamilyFacts.Normalize(raw), ct).ConfigureAwait(false);
        return answer is { Ok: true, Value: { } added }
            ? (added.Fact, null)
            : (null, answer.Error ?? ApiError.Transport("no answer"));
    }

    /// <summary>Remove one: whoever added it, or the owner.</summary>
    public async Task<ApiError?> RemoveAsync(long factId, CancellationToken ct = default)
    {
        var answer = await api.RemoveAssistantFact(factId, ct).ConfigureAwait(false);
        return answer.Ok ? null : answer.Error ?? ApiError.Transport("no answer");
    }

    /// <summary>Remove every fact at once — the owner's.</summary>
    public async Task<ApiError?> RemoveAllAsync(CancellationToken ct = default)
    {
        var answer = await api.RemoveAllAssistantFacts(ct).ConfigureAwait(false);
        return answer.Ok ? null : answer.Error ?? ApiError.Transport("no answer");
    }
}

/// <summary>What the Add dialog shows each time it opens: the words, whether they were cut, and what went wrong last.</summary>
/// <param name="Text">What the field holds.</param>
/// <param name="WasCut">A message's words were cut to fit — said under the field, once.</param>
/// <param name="Problem">Why the last Add saved nothing, in words; null the first time.</param>
public sealed record FactDraft(string Text, bool WasCut, string? Problem);

/// <summary>
/// One Add, from the dialog to a saved fact — the Family Facts card's and a message's menu's alike, so the two cannot
/// differ. A WinUI window shows one dialog at a time, so the consent question is not drawn over Add: Add closes, the
/// question is asked where it is needed (<see cref="ConsentedAsk"/>: before the request for a member who has not agreed,
/// and once after the server's own <c>assistant_consent_required</c>), and whatever did not save opens Add again with the
/// words kept and the reason under them. "Not Now" sends nothing and goes back to Add.
/// </summary>
public static class FactAdding
{
    /// <summary>Must the member be asked before a fact is sent? Only where there is somebody named to agree to.</summary>
    public static bool AsksFirst(string? processor, string? agreedAt) => BackdropConsent.AsksFirst(processor, agreedAt);

    /// <param name="start">What the field starts with: empty, or a message's words.</param>
    /// <param name="ask">The Add dialog: the text to save, or null when it was cancelled.</param>
    /// <param name="asksFirst">Read on each Add, from the session as it is then (<see cref="AsksFirst"/>).</param>
    /// <param name="agree">The consent question, and the answer recorded on the server: true only on a yes it has kept.</param>
    /// <param name="add">The request (<see cref="FactsModel.AddAsync"/>).</param>
    /// <param name="say">The reader's language, for the reason under the field.</param>
    /// <returns>The fact as the server kept it, or null when nothing was saved.</returns>
    public static async Task<AssistantFactDto?> RunAsync(
        FactPrefill start,
        Func<FactDraft, Task<string?>> ask,
        Func<bool> asksFirst,
        Func<Task<bool>> agree,
        Func<string, Task<(AssistantFactDto? Fact, ApiError? Error)>> add,
        IStringCatalog say)
    {
        ArgumentNullException.ThrowIfNull(ask);
        ArgumentNullException.ThrowIfNull(add);
        ArgumentNullException.ThrowIfNull(say);
        var draft = new FactDraft(start.Text, start.WasCut, null);
        while (true)
        {
            var typed = await ask(draft).ConfigureAwait(true);
            if (typed is null)
            {
                return null;
            }
            var outcome = await ConsentedAsk.RunAsync(asksFirst, agree, () => add(typed)).ConfigureAwait(true);
            if (outcome.Value is { } fact)
            {
                return fact;
            }
            // "Not Now": nothing went anywhere, and there is nothing to say — Add again, as it was.
            if (outcome.Declined)
            {
                draft = new FactDraft(typed, false, null);
                continue;
            }
            var failure = FamilyFacts.Failure(outcome.Error ?? ApiError.Transport("no answer"), FactAction.Add, say);
            draft = new FactDraft(
                typed,
                false,
                failure.Kind == FactFailureKind.Message ? failure.Words : say.Get("The server refused it."));
        }
    }
}
