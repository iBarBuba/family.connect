using System.Globalization;
using FamilyConnect.App.Logic;
using FamilyConnect.Core;
using FamilyConnect.Core.Protocol;
using Xunit;

namespace FamilyConnect.App.Logic.Tests;

/// <summary>
/// Saving attachments (#138, the Windows part #185): what can be saved and shared, what the menu lists when a message has
/// several, and what the saved file is called — the rule and the names every client shares (iOS
/// <c>AttachmentSavingTests</c>, Android <c>AttachmentSavingTest</c>, with the same vectors).
/// </summary>
public sealed class AttachmentSavingTests
{
    private static readonly IStringCatalog Say = EnglishCatalog.Instance;

    private static readonly AttachmentDto Photo = new(1, "photo", "image/jpeg");
    private static readonly AttachmentDto Video = new(2, "video", "video/mp4");
    private static readonly AttachmentDto Gif = new(3, "video", "video/mp4", Animation: true);
    private static readonly AttachmentDto Sticker = new(4, "photo", "image/webp", Sticker: true);
    private static readonly AttachmentDto Round = new(5, "video", "video/mp4", Round: true);
    private static readonly AttachmentDto Audio = new(6, "audio", "audio/mp4");
    private static readonly AttachmentDto File = new(7, "file", "application/pdf", Name: "Invoice 2026.pdf");
    private static readonly AttachmentDto Place = new(8, "location", "application/json", Latitude: 51.5, Longitude: -0.1);

    /// <summary>2026-12-15 08:00:12 UTC.</summary>
    private static readonly DateTimeOffset Sent = DateTimeOffset.FromUnixTimeSeconds(1_797_321_612);

    private static string Name(AttachmentDto attachment, params AttachmentDto[] with) =>
        AttachmentFiles.SaveName(attachment, with.Length == 0 ? [attachment] : with, Sent, TimeZoneInfo.Utc, Say);

    // ---- what can be saved --------------------------------------------------------------------------------------------

    [Fact]
    public void EveryKindWithAFileCanBeSavedButALocationCannot()
    {
        foreach (var attachment in new[] { Photo, Video, Gif, Sticker, Round, Audio, File })
        {
            Assert.True(AttachmentFiles.HasFile(attachment), attachment.Kind);
        }
        Assert.False(AttachmentFiles.HasFile(Place));
    }

    [Fact]
    public void ShareHandsOverTheFirstAttachmentWithAFile()
    {
        Assert.Null(AttachmentFiles.ShareTarget([Place]));
        Assert.Equal(Photo, AttachmentFiles.ShareTarget([Place, Photo]));
        Assert.Equal(Photo, AttachmentFiles.ShareTarget([Photo, Place]));
        Assert.Null(AttachmentFiles.ShareTarget([]));
    }

    [Fact]
    public void SeveralAttachmentsAreListedByNameOrNumberedKind()
    {
        var second = Photo with { Id = 10 };
        Assert.Equal(
            ["Photo 1", "Photo 2", "Invoice 2026.pdf", "Video"],
            AttachmentFiles.Choices([Place, Photo, second, File, Video], Say).Select(choice => choice.Label));
        // Open file lists the files only.
        Assert.Equal(
            ["Invoice 2026.pdf", "b.pdf"],
            AttachmentFiles.Files([Photo, File, File with { Id = 11, Name = "b.pdf" }], Say).Select(choice => choice.Label));
    }

    // ---- the name -----------------------------------------------------------------------------------------------------

    [Fact]
    public void ANamelessAttachmentIsNamedByItsKindAndWhenItWasSent()
    {
        Assert.Equal("Photo 2026-12-15 08.00.12.jpg", Name(Photo));
        Assert.Equal("Video 2026-12-15 08.00.12.mp4", Name(Video));
        Assert.Equal("GIF 2026-12-15 08.00.12.mp4", Name(Gif));
        Assert.Equal("Sticker 2026-12-15 08.00.12.webp", Name(Sticker));
        Assert.Equal("Video message 2026-12-15 08.00.12.mp4", Name(Round));
        Assert.Equal("Audio 2026-12-15 08.00.12.m4a", Name(Audio));
    }

    [Fact]
    public void AFileKeepsItsOwnNameCleanedForWindows()
    {
        Assert.Equal("Invoice 2026.pdf", Name(File));
        // A path is reduced to its last part. (What Windows alone refuses, such as ':', is pinned in AttachmentFilesTests
        // only where every runner agrees: CI runs this suite on Linux too.)
        Assert.Equal("a.pdf", Name(File with { Name = @"..\private\a.pdf" }));
        Assert.Equal("_CON.txt", Name(File with { Name = "CON.txt" }));
        // An empty name is no name: named, and numbered, by its kind.
        Assert.Equal("Photo 2026-12-15 08.00.12.jpg", Name(Photo with { Name = "" }));
    }

    [Fact]
    public void TheSecondAndLaterOfAKindAreNumberedPerKind()
    {
        var second = Photo with { Id = 10 };
        var third = Photo with { Id = 11 };
        AttachmentDto[] message = [Photo, Video, second, File, third];
        Assert.Equal("Photo 2026-12-15 08.00.12.jpg", Name(Photo, message));
        Assert.Equal("Photo 2026-12-15 08.00.12 (2).jpg", Name(second, message));
        Assert.Equal("Photo 2026-12-15 08.00.12 (3).jpg", Name(third, message));
        // A photo and a video sent together are each the first of their kind.
        Assert.Equal("Video 2026-12-15 08.00.12.mp4", Name(Video, message));
    }

    /// <summary>
    /// The device's zone, Gregorian, ASCII digits and dots — whatever the reader's culture. Finnish spells the time separator
    /// <c>.</c> and Arabic writes its own digits; neither may reach a file name by way of the format string.
    /// </summary>
    [Fact]
    public void TheTimeIsTheDevicesPaddedGregorianAndDotted()
    {
        var tokyo = TimeZoneInfo.CreateCustomTimeZone("UTC+9", TimeSpan.FromHours(9), "UTC+9", "UTC+9");
        Assert.Equal("2026-12-15 17.00.12", AttachmentFiles.Timestamp(Sent, tokyo));
        Assert.Equal("2026-01-02 03.04.05", AttachmentFiles.Timestamp(new DateTimeOffset(2026, 1, 2, 3, 4, 5, TimeSpan.Zero), TimeZoneInfo.Utc));
        var before = CultureInfo.CurrentCulture;
        try
        {
            foreach (var name in new[] { "fi-FI", "ar-SA", "th-TH", "ja-JP" })
            {
                CultureInfo.CurrentCulture = new CultureInfo(name);
                Assert.Equal("2026-12-15 08.00.12", AttachmentFiles.Timestamp(Sent, TimeZoneInfo.Utc));
            }
        }
        finally
        {
            CultureInfo.CurrentCulture = before;
        }
    }

    [Fact]
    public void EveryTypeTheServerAcceptsGetsItsOwnExtension()
    {
        var expected = new Dictionary<string, (string Kind, string Extension)>
        {
            ["image/jpeg"] = ("photo", "jpg"),
            ["image/png"] = ("photo", "png"),
            ["image/heic"] = ("photo", "heic"),
            ["image/heif"] = ("photo", "heif"),
            ["image/webp"] = ("photo", "webp"),
            ["video/mp4"] = ("video", "mp4"),
            ["video/quicktime"] = ("video", "mov"),
            ["audio/mp4"] = ("audio", "m4a"),
            ["audio/m4a"] = ("audio", "m4a"),
            ["audio/mpeg"] = ("audio", "mp3"),
            ["audio/wav"] = ("audio", "wav"),
            ["audio/ogg"] = ("audio", "ogg"),
        };
        Assert.Equal(12, expected.Count);
        foreach (var (mime, (kind, extension)) in expected)
        {
            Assert.Equal(extension, AttachmentFiles.Extension(new AttachmentDto(1, kind, mime)));
        }
        // A parameter and a capital letter change nothing; a type the server does not take is the kind's usual one.
        Assert.Equal("m4a", AttachmentFiles.Extension(new AttachmentDto(1, "audio", "Audio/MP4; codecs=mp4a.40.2")));
        Assert.Equal("mp4", AttachmentFiles.Extension(new AttachmentDto(1, "video", "video/x-unknown")));
        Assert.Equal("jpg", AttachmentFiles.Extension(new AttachmentDto(1, "photo")));
    }

    [Fact]
    public void AMessagesTimeComesFromItsStamp()
    {
        var message = new MessageDto(1, 42, 7, null, "", "2026-12-15T08:00:12Z");
        Assert.Equal(Sent, AttachmentFiles.SentAt(message));
    }

    // ---- the viewer -----------------------------------------------------------------------------------------------------

    [Fact]
    public void CtrlSSavesInTheViewerAndTheArrowsStillPage()
    {
        var album = new MediaAlbum([Photo, Video], 0);
        Assert.Equal(ViewerKey.Save, album.Key("S", control: true));
        Assert.Equal(ViewerKey.None, album.Key("S"));
        Assert.Equal(ViewerKey.Next, album.Key("Right", control: true));
        Assert.Equal(ViewerKey.Close, album.Key("Escape"));
    }

    /// <summary>The viewer holds the message's photos and videos, and counts them as the menu does.</summary>
    [Fact]
    public void TheViewerNamesThePageOnScreen()
    {
        var second = Photo with { Id = 10 };
        var album = new MediaAlbum([Photo, Video, second], 2, sentAt: Sent);
        Assert.Equal("Photo 2026-12-15 08.00.12 (2).jpg", album.SaveName(TimeZoneInfo.Utc, Say, DateTimeOffset.UnixEpoch));
        // Opened without a time — a message this window does not draw — it is named for now.
        var unknown = new MediaAlbum([Photo], 0);
        Assert.Equal("Photo 1970-01-01 00.00.00.jpg", unknown.SaveName(TimeZoneInfo.Utc, Say, DateTimeOffset.UnixEpoch));
    }
}
