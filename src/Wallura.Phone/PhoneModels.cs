namespace Wallura.Phone;

/// <summary>Einstellungen des lokalen Servers. Standardmäßig aus.</summary>
public sealed class PhoneDashboardOptions
{
    public int Port { get; set; } = 7345;
    public string BindAddress { get; set; } = "0.0.0.0";
    public bool Enabled { get; set; }
    public string DeviceName { get; set; } = "Mein PC";
}

public sealed record PhoneShortcut(string Id, string Label, string Icon, bool Dangerous);

public sealed record PhoneMedia(
    bool HasMedia,
    string Title,
    string Artist,
    bool IsPlaying,
    double Progress);

/// <summary>Momentaufnahme für das Handy. Enthält nie Tokens oder Pfade.</summary>
public sealed record PhoneState(
    string Profile,
    bool Connected,
    string TimeText,
    string DateText,
    PhoneMedia Media,
    double CpuPercent,
    double RamPercent,
    string RamText,
    IReadOnlyList<PhoneShortcut> Shortcuts)
{
    public static PhoneState Empty { get; } = new(
        "Klassisch",
        true,
        "--:--",
        "",
        new PhoneMedia(false, "", "", false, 0),
        0,
        0,
        "",
        Array.Empty<PhoneShortcut>());
}

public sealed record PhoneDevice(
    string DeviceId,
    string Name,
    DateTimeOffset CreatedAt,
    DateTimeOffset LastSeen);

public sealed record PairingCode(string Code, DateTimeOffset ExpiresAt);

public sealed record PhoneActionResult(bool Success, string? Error = null, int StatusCode = 200)
{
    public static PhoneActionResult Ok() => new(true);

    public static PhoneActionResult Fail(string error, int statusCode) => new(false, error, statusCode);
}

public sealed record PhoneActionLogEntry(
    DateTimeOffset Timestamp,
    string DeviceId,
    string DeviceName,
    string Action,
    bool Success,
    string? Error);

/// <summary>Liefert den Zustand, den das Handy anzeigt.</summary>
public interface IPhoneStateProvider
{
    Task<PhoneState> GetStateAsync(CancellationToken cancellationToken);
}

/// <summary>Führt eine erlaubte Aktion aus (Herunterfahren, Sperren, Mediensteuerung …).</summary>
public interface IPhoneActionHandler
{
    Task<PhoneActionResult> ExecuteAsync(string actionId, CancellationToken cancellationToken);
}

/// <summary>Feste Zustandslieferung – für Tests und als ruhiger Leerzustand.</summary>
public sealed class StaticPhoneStateProvider : IPhoneStateProvider
{
    private readonly PhoneState _state;

    public StaticPhoneStateProvider(PhoneState? state = null) => _state = state ?? PhoneState.Empty;

    public Task<PhoneState> GetStateAsync(CancellationToken cancellationToken) => Task.FromResult(_state);
}

/// <summary>Handler mit Rückruf und eigener Erlaubnisliste.</summary>
public sealed class DelegatePhoneActionHandler : IPhoneActionHandler
{
    private readonly Func<string, CancellationToken, Task<PhoneActionResult>> _handler;

    public DelegatePhoneActionHandler(Func<string, CancellationToken, Task<PhoneActionResult>> handler)
        => _handler = handler;

    public Task<PhoneActionResult> ExecuteAsync(string actionId, CancellationToken cancellationToken)
        => _handler(actionId, cancellationToken);
}
