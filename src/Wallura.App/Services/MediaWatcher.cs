using Windows.Media.Control;

namespace Wallura.App.Services;

public sealed record MediaSnapshot(
    bool HasMedia,
    string Title,
    string Artist,
    string Album,
    string SourceApp,
    bool IsPlaying,
    TimeSpan Position,
    TimeSpan Duration)
{
    public static readonly MediaSnapshot Empty = new(false, "", "", "", "", false, TimeSpan.Zero, TimeSpan.Zero);

    public double Progress => Duration.TotalMilliseconds <= 0
        ? 0
        : Math.Clamp(Position.TotalMilliseconds / Duration.TotalMilliseconds, 0, 1);
}

/// <summary>
/// Liest Titel, Künstler und Steuerung über die Windows-Mediensteuerung (SMTC).
/// Alle Abfragen laufen asynchron; fehlt ein Player, bleibt der Zustand leer.
/// </summary>
public sealed class MediaWatcher : IDisposable
{
    private readonly CancellationTokenSource _cts = new();
    private GlobalSystemMediaTransportControlsSessionManager? _manager;
    private bool _started;

    public MediaSnapshot Current { get; private set; } = MediaSnapshot.Empty;

    public event Action<MediaSnapshot>? Changed;

    public async Task StartAsync()
    {
        if (_started)
        {
            return;
        }

        _started = true;
        try
        {
            _manager = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
        }
        catch (Exception)
        {
            _manager = null;
        }

        _ = Task.Run(() => PollAsync(_cts.Token));
    }

    private async Task PollAsync(CancellationToken token)
    {
        while (!token.IsCancellationRequested)
        {
            try
            {
                var snapshot = await ReadAsync();
                if (!Equals(snapshot, Current))
                {
                    Current = snapshot;
                    Changed?.Invoke(snapshot);
                }
            }
            catch (Exception)
            {
                // Kein Player, Rechte oder Timing – ruhiger Leerzustand.
            }

            try
            {
                await Task.Delay(1500, token);
            }
            catch (OperationCanceledException)
            {
                return;
            }
        }
    }

    private async Task<MediaSnapshot> ReadAsync()
    {
        var manager = _manager;
        if (manager is null)
        {
            _manager = manager = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
        }

        var session = manager.GetCurrentSession();
        if (session is null)
        {
            return MediaSnapshot.Empty;
        }

        var properties = await session.TryGetMediaPropertiesAsync();
        var playback = session.GetPlaybackInfo();
        var timeline = session.GetTimelineProperties();

        return new MediaSnapshot(
            true,
            properties?.Title ?? "",
            properties?.Artist ?? "",
            properties?.AlbumTitle ?? "",
            session.SourceAppUserModelId ?? "",
            playback.PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing,
            timeline.Position,
            timeline.EndTime > timeline.StartTime ? timeline.EndTime - timeline.StartTime : TimeSpan.Zero);
    }

    public async Task TogglePlayPauseAsync()
    {
        var session = _manager?.GetCurrentSession();
        if (session is null)
        {
            return;
        }

        try
        {
            if (Current.IsPlaying)
            {
                await session.TryPauseAsync();
            }
            else
            {
                await session.TryPlayAsync();
            }
        }
        catch (Exception)
        {
        }
    }

    public async Task NextAsync()
    {
        var session = _manager?.GetCurrentSession();
        if (session is null)
        {
            return;
        }

        try
        {
            await session.TrySkipNextAsync();
        }
        catch (Exception)
        {
        }
    }

    public async Task PreviousAsync()
    {
        var session = _manager?.GetCurrentSession();
        if (session is null)
        {
            return;
        }

        try
        {
            await session.TrySkipPreviousAsync();
        }
        catch (Exception)
        {
        }
    }

    /// <summary>Bild des Albums – in dieser Fassung nicht dekodiert, die Oberfläche zeigt eine ruhige Fläche.</summary>
    public Task<byte[]?> GetThumbnailAsync() => Task.FromResult<byte[]?>(null);

    public void Dispose()
    {
        _cts.Cancel();
        _cts.Dispose();
    }
}
