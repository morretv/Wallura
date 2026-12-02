namespace Wallura.Phone;

/// <summary>
/// Erlaubte Aktionen des Handys. Diese Liste steht ausschließlich auf dem PC – das Handy
/// kann keine eigenen Aktionen einschleusen. Gefährliche Aktionen brauchen zusätzlich
/// eine Bestätigung.
/// </summary>
public static class PhoneActions
{
    public const string Shutdown = "shutdown";
    public const string Restart = "restart";
    public const string Lock = "lock";
    public const string Sleep = "sleep";
    public const string OpenMusic = "open-music";
    public const string MediaPrevious = "media-prev";
    public const string MediaPlayPause = "media-playpause";
    public const string MediaNext = "media-next";
    public const string LaunchApp = "launch-app";
    public const string OpenLibrary = "open-library";

    private static readonly HashSet<string> Allowed = new(StringComparer.Ordinal)
    {
        Shutdown, Restart, Lock, Sleep, OpenMusic, MediaPrevious, MediaPlayPause,
        MediaNext, LaunchApp, OpenLibrary,
    };

    private static readonly HashSet<string> Dangerous = new(StringComparer.Ordinal)
    {
        Shutdown, Restart, Sleep,
    };

    public static bool IsAllowed(string? actionId) => actionId is not null && Allowed.Contains(actionId);

    public static bool IsDangerous(string? actionId) => actionId is not null && Dangerous.Contains(actionId);

    public static IReadOnlyCollection<string> All => Allowed;

    /// <summary>Standard-Anzeige für das Handy; die Beschriftungen sind deutsch.</summary>
    public static IReadOnlyList<PhoneShortcut> DefaultShortcuts { get; } = new[]
    {
        new PhoneShortcut(MediaPrevious, "Zurück", "prev", false),
        new PhoneShortcut(MediaPlayPause, "Pause", "play", false),
        new PhoneShortcut(MediaNext, "Weiter", "next", false),
        new PhoneShortcut(OpenMusic, "Musik öffnen", "music", false),
        new PhoneShortcut(OpenLibrary, "Bibliothek", "library", false),
        new PhoneShortcut(Lock, "Sperren", "lock", false),
        new PhoneShortcut(Restart, "Neu starten", "restart", true),
        new PhoneShortcut(Shutdown, "Herunterfahren", "power", true),
    };

    /// <summary>Handler, der nur die Erlaubnisliste kennt und sonst nichts tut.</summary>
    public sealed class AllowlistHandler : IPhoneActionHandler
    {
        private readonly Func<string, CancellationToken, Task<PhoneActionResult>>? _callback;

        public AllowlistHandler(Func<string, CancellationToken, Task<PhoneActionResult>>? callback = null)
            => _callback = callback;

        public async Task<PhoneActionResult> ExecuteAsync(string actionId, CancellationToken cancellationToken)
        {
            if (!IsAllowed(actionId))
            {
                return PhoneActionResult.Fail("unknown_action", 400);
            }

            if (_callback is null)
            {
                return PhoneActionResult.Ok();
            }

            return await _callback(actionId, cancellationToken).ConfigureAwait(false);
        }
    }
}
