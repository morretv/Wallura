using System.Diagnostics;
using System.Runtime.InteropServices;
using Wallura.Phone;

namespace Wallura.App.Services;

/// <summary>Liefert dem Handy den aktuellen Zustand (nie Tokens oder Pfade).</summary>
public sealed class PhoneStateBridge : IPhoneStateProvider
{
    private readonly AppServices _services;
    private string _profile = "Klassisch";

    public PhoneStateBridge(AppServices services) => _services = services;

    public string Profile
    {
        get => _profile;
        set => _profile = value;
    }

    public Task<PhoneState> GetStateAsync(CancellationToken cancellationToken)
    {
        var media = _services.Media.Current;
        var memory = _services.Status.Memory();
        var cpu = _services.Status.CpuPercent();

        var shortcuts = _profile switch
        {
            "Gaming" => new List<PhoneShortcut>
            {
                new("media-playpause", "Musik", "\uE768", false),
                new("lock", "Sperren", "\uE72E", false),
                new("open-library", "Bibliothek", "\uE8FD", false),
                new("shutdown", "Herunterfahren", "\uE7E8", true),
            },
            "Arbeit" => new List<PhoneShortcut>
            {
                new("media-playpause", "Musik", "\uE768", false),
                new("open-music", "Musik-App", "\uE8D6", false),
                new("lock", "Sperren", "\uE72E", false),
                new("sleep", "Ruhezustand", "\uE708", true),
            },
            _ => new List<PhoneShortcut>
            {
                new("media-playpause", "Wiedergabe", "\uE768", false),
                new("lock", "Sperren", "\uE72E", false),
                new("restart", "Neustart", "\uE777", true),
                new("shutdown", "Herunterfahren", "\uE7E8", true),
            },
        };

        return Task.FromResult(new PhoneState(
            _profile,
            true,
            DateTime.Now.ToString("HH:mm"),
            DateTime.Now.ToString("dddd, d. MMMM"),
            new PhoneMedia(media.HasMedia, media.Title, media.Artist, media.IsPlaying, media.Progress),
            Math.Round(cpu, 1),
            Math.Round(memory.Percent, 1),
            memory.TotalGb > 0 ? $"{memory.UsedGb:0.0} / {memory.TotalGb:0.0} GB" : "",
            shortcuts));
    }
}

/// <summary>Führt die vom Server erlaubten Aktionen aus. Nur diese Liste ist möglich.</summary>
public sealed class PhoneActionBridge : IPhoneActionHandler
{
    private readonly AppServices _services;

    public PhoneActionBridge(AppServices services) => _services = services;

    /// <summary>Wird ausgelöst, wenn das Handy die Bibliothek öffnen will.</summary>
    public event Action? OpenLibraryRequested;

    public async Task<PhoneActionResult> ExecuteAsync(string actionId, CancellationToken cancellationToken)
    {
        try
        {
            switch (actionId)
            {
                case "media-playpause":
                    await _services.Media.TogglePlayPauseAsync();
                    return PhoneActionResult.Ok();
                case "media-next":
                    await _services.Media.NextAsync();
                    return PhoneActionResult.Ok();
                case "media-prev":
                    await _services.Media.PreviousAsync();
                    return PhoneActionResult.Ok();
                case "open-library":
                    OpenLibraryRequested?.Invoke();
                    return PhoneActionResult.Ok();
                case "open-music":
                    Process.Start(new ProcessStartInfo("mswindowsmusic:") { UseShellExecute = true });
                    return PhoneActionResult.Ok();
                case "lock":
                    LockWorkStation();
                    return PhoneActionResult.Ok();
                case "sleep":
                    System.Windows.Forms.Application.SetSuspendState(
                        System.Windows.Forms.PowerState.Suspend, force: false, disableWakeEvent: false);
                    return PhoneActionResult.Ok();
                case "restart":
                    Process.Start(new ProcessStartInfo("shutdown", "/r /t 0") { CreateNoWindow = true, UseShellExecute = false });
                    return PhoneActionResult.Ok();
                case "shutdown":
                    Process.Start(new ProcessStartInfo("shutdown", "/s /t 0") { CreateNoWindow = true, UseShellExecute = false });
                    return PhoneActionResult.Ok();
                default:
                    return PhoneActionResult.Fail("unknown_action", 400);
            }
        }
        catch (Exception ex)
        {
            _services.Log("Handy-Aktion " + actionId, ex);
            return PhoneActionResult.Fail("action_failed", 500);
        }
    }

    [DllImport("user32.dll")]
    private static extern bool LockWorkStation();
}
