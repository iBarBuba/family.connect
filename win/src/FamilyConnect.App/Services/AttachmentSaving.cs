using System.Diagnostics;
using FamilyConnect.App.Logic;
using Windows.Storage;
using Windows.Storage.Pickers;
using Windows.System;

namespace FamilyConnect.App.Services;

/// <summary>
/// Handing an attachment's bytes to the reader: saved where they choose, shown in its folder, or opened by Windows (#185).
/// </summary>
internal static class AttachmentSaving
{
    /// <summary>
    /// Where an opened attachment's copy goes, one folder per attachment so two files of the same name never meet. Its own
    /// folder under the app's temporary one: the rest of <c>%TEMP%\FamilyConnect</c> holds a send's prepared files, which a
    /// queued message may still need.
    /// </summary>
    private static string OpenedRoot => Path.Combine(Path.GetTempPath(), "FamilyConnect", "opened");

    /// <summary>
    /// Ask where, and write it there. The WinRT save picker, as md.win uses it: a desktop app must name the window that owns
    /// the picker or it throws. Answers the file written, or null when the picker was closed.
    /// </summary>
    public static async Task<StorageFile?> SaveAsync(nint window, string suggestedName, byte[] bytes)
    {
        var safe = AttachmentFiles.SafeFileName(suggestedName);
        var extension = Path.GetExtension(safe);
        if (string.IsNullOrEmpty(extension))
        {
            extension = ".bin";
        }
        var picker = new FileSavePicker
        {
            SuggestedStartLocation = PickerLocationId.Downloads,
            SuggestedFileName = Path.GetFileNameWithoutExtension(safe),
            DefaultFileExtension = extension,
        };
        // The choice's label is the extension itself, which needs no translating.
        picker.FileTypeChoices.Add(extension.TrimStart('.').ToUpperInvariant(), [extension]);
        WinRT.Interop.InitializeWithWindow.Initialize(picker, window);
        var file = await picker.PickSaveFileAsync();
        if (file is null)
        {
            return null;
        }
        await FileIO.WriteBytesAsync(file, bytes);
        return file;
    }

    /// <summary>
    /// Open it with whatever Windows opens such a file with. Answers whether Windows took it — false when nothing on this PC
    /// opens the type, which is said, not swallowed.
    /// </summary>
    public static async Task<bool> OpenAsync(long id, string name, byte[] bytes)
    {
        var folder = Path.Combine(OpenedRoot, Math.Max(id, 0).ToString(System.Globalization.CultureInfo.InvariantCulture));
        Directory.CreateDirectory(folder);
        var path = Path.Combine(folder, AttachmentFiles.SafeFileName(name));
        // Opened before: the copy is still here, and may still be open in its app — which would refuse a second write.
        if (!File.Exists(path))
        {
            await File.WriteAllBytesAsync(path, bytes);
        }
        var file = await StorageFile.GetFileFromPathAsync(path);
        return await Launcher.LaunchFileAsync(file);
    }

    /// <summary>File Explorer, at the saved file's folder with the file selected.</summary>
    public static async Task ShowInFolderAsync(StorageFile file)
    {
        var folder = Path.GetDirectoryName(file.Path);
        if (!string.IsNullOrEmpty(folder))
        {
            var options = new FolderLauncherOptions();
            options.ItemsToSelect.Add(file);
            if (await Launcher.LaunchFolderPathAsync(folder, options))
            {
                return;
            }
        }
        // The launcher declined (a folder it cannot reach on the app's behalf): Explorer's own switch does the same.
        Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{file.Path}\"") { UseShellExecute = false });
    }

    /// <summary>
    /// At launch: the copies the share window and Open left behind last time — they are only ever needed while the other
    /// app reads them, and nothing removed them before (#185). The share folder and the opened files go; so do loose files
    /// at the root of <c>%TEMP%\FamilyConnect</c>, which is where Open used to write. Its other folders hold a send's
    /// prepared files and are left alone. A file still open in its app cannot be removed and is simply kept for next time.
    /// </summary>
    public static void RemoveTemporaryCopies()
    {
        string? share = null;
        try
        {
            share = Path.Combine(ApplicationData.Current.TemporaryFolder.Path, "Share");
        }
        catch (InvalidOperationException)
        {
            // Run without a package (a developer's F5): there is no app data, so there was no share folder either.
        }
        foreach (var folder in new[] { share, OpenedRoot })
        {
            if (folder is not null && Directory.Exists(folder))
            {
                foreach (var entry in Directory.EnumerateFileSystemEntries(folder))
                {
                    Remove(entry);
                }
            }
        }
        var root = Path.Combine(Path.GetTempPath(), "FamilyConnect");
        if (Directory.Exists(root))
        {
            foreach (var loose in Directory.EnumerateFiles(root))
            {
                Remove(loose);
            }
        }
    }

    private static void Remove(string path)
    {
        try
        {
            if (Directory.Exists(path))
            {
                Directory.Delete(path, recursive: true);
            }
            else
            {
                File.Delete(path);
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            Diagnostics.Write($"removing a temporary copy: {e.GetType().Name}");
        }
    }
}
