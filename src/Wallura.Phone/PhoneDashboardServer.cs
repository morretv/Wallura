using System.Collections.Concurrent;
using System.Net;
using System.Net.WebSockets;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Hosting.Server;
using Microsoft.AspNetCore.Hosting.Server.Features;
using Microsoft.AspNetCore.Http;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

namespace Wallura.Phone;

/// <summary>
/// Kleiner lokaler Server für das Handy-Dashboard. Aus, solange <see cref="PhoneDashboardOptions.Enabled"/>
/// nicht gesetzt ist; lauscht nur im lokalen Netz; jede Aktion braucht ein Geräte-Token.
/// </summary>
public sealed class PhoneDashboardServer : IAsyncDisposable
{
    private static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web);

    private readonly PhoneDashboardOptions _options;
    private readonly IPhoneStateProvider _stateProvider;
    private readonly IPhoneActionHandler _actionHandler;

    private readonly object _gate = new();
    private readonly Dictionary<string, PairingEntry> _codes = new(StringComparer.Ordinal);
    private readonly Dictionary<string, PhoneDeviceRecord> _devices = new(StringComparer.Ordinal);
    private readonly Dictionary<string, DateTimeOffset> _lastAction = new(StringComparer.Ordinal);
    private readonly Dictionary<string, int> _pairFailures = new(StringComparer.Ordinal);
    private readonly Queue<PhoneActionLogEntry> _log = new();
    private readonly List<WebSocket> _sockets = new();

    private WebApplication? _app;
    private CancellationTokenSource? _pushLoop;

    public PhoneDashboardServer(
        PhoneDashboardOptions options,
        IPhoneStateProvider stateProvider,
        IPhoneActionHandler? actionHandler = null)
    {
        _options = options ?? throw new ArgumentNullException(nameof(options));
        _stateProvider = stateProvider ?? throw new ArgumentNullException(nameof(stateProvider));
        _actionHandler = actionHandler ?? new PhoneActions.AllowlistHandler();
    }

    /// <summary>Tatsächlich gebundener Port (nach <see cref="StartAsync"/>; bei Port 0 der echte Port).</summary>
    public int Port { get; private set; }

    public bool IsRunning => _app is not null;

    /// <summary>Meldet jede ausgeführte Aktion (für das Protokoll in den Einstellungen).</summary>
    public event Action<PhoneActionLogEntry>? ActionLogged;

    public IReadOnlyList<PhoneDevice> Devices
    {
        get
        {
            lock (_gate)
            {
                return _devices.Values
                    .Select(d => new PhoneDevice(d.DeviceId, d.Name, d.CreatedAt, d.LastSeen))
                    .OrderBy(d => d.CreatedAt)
                    .ToList();
            }
        }
    }

    public IReadOnlyList<PhoneActionLogEntry> ActionLog
    {
        get
        {
            lock (_gate)
            {
                return _log.ToList();
            }
        }
    }

    /// <summary>Erzeugt einen Einmal-Code (6 Ziffern, 5 Minuten gültig).</summary>
    public PairingCode CreatePairingCode()
    {
        var code = RandomNumberGenerator.GetInt32(0, 1_000_000).ToString("D6");
        var expires = DateTimeOffset.UtcNow.AddMinutes(5);
        lock (_gate)
        {
            // Abgelaufene Codes aufräumen.
            foreach (var stale in _codes.Where(p => p.Value.ExpiresAt <= DateTimeOffset.UtcNow).Select(p => p.Key).ToList())
            {
                _codes.Remove(stale);
            }

            _codes[code] = new PairingEntry(expires);
        }

        return new PairingCode(code, expires);
    }

    public bool RevokeDevice(string deviceId)
    {
        lock (_gate)
        {
            return _devices.Remove(deviceId);
        }
    }

    public async Task StartAsync(CancellationToken cancellationToken = default)
    {
        if (_app is not null)
        {
            return;
        }

        var builder = WebApplication.CreateSlimBuilder();
        builder.Logging.ClearProviders();
        builder.WebHost.UseUrls($"http://{_options.BindAddress}:{_options.Port}");

        var app = builder.Build();

        // Nur lokale Netze – vor jeder Route.
        app.Use(async (context, next) =>
        {
            if (!PrivateNetwork.IsPrivate(context.Connection.RemoteIpAddress))
            {
                context.Response.StatusCode = StatusCodes.Status403Forbidden;
                await context.Response.WriteAsJsonAsync(new { error = "forbidden" }, JsonOptions, cancellationToken)
                    .ConfigureAwait(false);
                return;
            }

            await next().ConfigureAwait(false);
        });

        app.UseWebSockets(new WebSocketOptions { KeepAliveInterval = TimeSpan.FromSeconds(30) });

        app.MapGet("/api/health", () => Results.Json(new { ok = true, name = "wallura-phone" }, JsonOptions));

        app.MapGet("/", async (HttpContext context) => await ServeEmbeddedAsync(context, "wallura.phone.index.html", "text/html; charset=utf-8")
            .ConfigureAwait(false));
        app.MapGet("/app.css", async (HttpContext context) => await ServeEmbeddedAsync(context, "wallura.phone.app.css", "text/css; charset=utf-8")
            .ConfigureAwait(false));
        app.MapGet("/app.js", async (HttpContext context) => await ServeEmbeddedAsync(context, "wallura.phone.app.js", "text/javascript; charset=utf-8")
            .ConfigureAwait(false));

        app.MapPost("/api/pair", PairAsync);
        app.MapGet("/api/state", GetStateAsync);
        app.MapPost("/api/action", PostActionAsync);
        app.Map("/ws", HandleSocketAsync);

        await app.StartAsync(cancellationToken).ConfigureAwait(false);
        _app = app;

        var addresses = app.Services.GetRequiredService<IServer>().Features.Get<IServerAddressesFeature>();
        var address = addresses?.Addresses.FirstOrDefault();
        Port = address is not null && Uri.TryCreate(address, UriKind.Absolute, out var uri)
            ? uri.Port
            : _options.Port;

        _pushLoop = new CancellationTokenSource();
        _ = PushLoopAsync(_pushLoop.Token);
    }

    public async Task StopAsync(CancellationToken cancellationToken = default)
    {
        _pushLoop?.Cancel();
        _pushLoop?.Dispose();
        _pushLoop = null;

        List<WebSocket> sockets;
        lock (_gate)
        {
            sockets = _sockets.ToList();
            _sockets.Clear();
        }

        foreach (var socket in sockets)
        {
            try
            {
                if (socket.State == WebSocketState.Open)
                {
                    await socket.CloseAsync(WebSocketCloseStatus.NormalClosure, "Aus", cancellationToken)
                        .ConfigureAwait(false);
                }

                socket.Dispose();
            }
            catch (Exception)
            {
                // Verbindung war schon weg.
            }
        }

        if (_app is { } app)
        {
            await app.StopAsync(cancellationToken).ConfigureAwait(false);
            await app.DisposeAsync().ConfigureAwait(false);
            _app = null;
        }

        lock (_gate)
        {
            _devices.Clear();
            _codes.Clear();
        }
    }

    // ---- Endpunkte -------------------------------------------------------
    private async Task PairAsync(HttpContext context)
    {
        PairRequest? request;
        try
        {
            request = await context.Request.ReadFromJsonAsync<PairRequest>(JsonOptions, context.RequestAborted)
                .ConfigureAwait(false);
        }
        catch (JsonException)
        {
            await FailAsync(context, 400, "bad_request").ConfigureAwait(false);
            return;
        }

        var code = request?.Code?.Trim() ?? "";
        var deviceName = string.IsNullOrWhiteSpace(request?.DeviceName) ? "Handy" : request!.DeviceName!.Trim();
        var remote = context.Connection.RemoteIpAddress?.ToString() ?? "?";

        PairingEntry? entry;
        lock (_gate)
        {
            _pairFailures.TryGetValue(remote, out var failures);
            if (failures >= 5)
            {
                entry = null;
            }
            else if (code.Length > 0 && _codes.TryGetValue(code, out var found)
                     && found.ExpiresAt > DateTimeOffset.UtcNow)
            {
                entry = found;
            }
            else
            {
                entry = null;
                _pairFailures[remote] = failures + 1;
            }
        }

        if (entry is null)
        {
            await FailAsync(context, 401, "bad_code").ConfigureAwait(false);
            return;
        }

        // Einmal-Code: nach Erfolg sofort entfernen.
        lock (_gate)
        {
            if (!_codes.Remove(code))
            {
                entry = null;
            }
            else
            {
                _pairFailures.Remove(remote);
            }
        }

        if (entry is null)
        {
            await FailAsync(context, 401, "bad_code").ConfigureAwait(false);
            return;
        }

        var token = Convert.ToHexString(RandomNumberGenerator.GetBytes(32)).ToLowerInvariant();
        var record = new PhoneDeviceRecord(
            Guid.NewGuid().ToString("N"),
            deviceName,
            HashToken(token),
            DateTimeOffset.UtcNow);

        lock (_gate)
        {
            _devices[record.DeviceId] = record;
        }

        await context.Response.WriteAsJsonAsync(new
        {
            token,
            deviceId = record.DeviceId,
            deviceName = record.Name,
        }, JsonOptions, context.RequestAborted).ConfigureAwait(false);
    }

    private async Task GetStateAsync(HttpContext context)
    {
        var device = Authenticate(context);
        if (device is null)
        {
            await FailAsync(context, 401, "unauthorized").ConfigureAwait(false);
            return;
        }

        var state = await _stateProvider.GetStateAsync(context.RequestAborted).ConfigureAwait(false);
        Touch(device.DeviceId);
        await context.Response.WriteAsJsonAsync(state, JsonOptions, context.RequestAborted).ConfigureAwait(false);
    }

    private async Task PostActionAsync(HttpContext context)
    {
        var device = Authenticate(context);
        if (device is null)
        {
            await FailAsync(context, 401, "unauthorized").ConfigureAwait(false);
            return;
        }

        ActionRequest? request;
        try
        {
            request = await context.Request.ReadFromJsonAsync<ActionRequest>(JsonOptions, context.RequestAborted)
                .ConfigureAwait(false);
        }
        catch (JsonException)
        {
            await FailAsync(context, 400, "bad_request").ConfigureAwait(false);
            return;
        }

        var action = request?.Action?.Trim() ?? "";
        if (!PhoneActions.IsAllowed(action))
        {
            await FailAsync(context, 400, "unknown_action").ConfigureAwait(false);
            return;
        }

        if (PhoneActions.IsDangerous(action) && request?.Confirm != true)
        {
            await FailAsync(context, 409, "confirmation_required").ConfigureAwait(false);
            return;
        }

        var throttled = false;
        lock (_gate)
        {
            if (_lastAction.TryGetValue(device.DeviceId, out var last)
                && DateTimeOffset.UtcNow - last < TimeSpan.FromSeconds(2))
            {
                throttled = true;
            }
            else
            {
                _lastAction[device.DeviceId] = DateTimeOffset.UtcNow;
            }
        }

        if (throttled)
        {
            context.Response.StatusCode = StatusCodes.Status429TooManyRequests;
            context.Response.Headers["Retry-After"] = "2";
            await context.Response.WriteAsJsonAsync(new { error = "too_many_requests", retry_after = 2 }, JsonOptions,
                context.RequestAborted).ConfigureAwait(false);
            Log(device, action, false, "too_many_requests");
            return;
        }

        PhoneActionResult result;
        try
        {
            result = await _actionHandler.ExecuteAsync(action, context.RequestAborted).ConfigureAwait(false);
        }
        catch (Exception ex)
        {
            result = PhoneActionResult.Fail("action_failed", 500);
            Log(device, action, false, ex.GetType().Name);
            await FailAsync(context, 500, "action_failed").ConfigureAwait(false);
            return;
        }

        if (result.Success)
        {
            Log(device, action, true, null);
            await context.Response.WriteAsJsonAsync(new { ok = true, action }, JsonOptions, context.RequestAborted)
                .ConfigureAwait(false);
            return;
        }

        Log(device, action, false, result.Error);
        await FailAsync(context, result.StatusCode, result.Error ?? "action_failed").ConfigureAwait(false);
    }

    // ---- WebSocket -------------------------------------------------------
    private async Task HandleSocketAsync(HttpContext context)
    {
        if (!context.WebSockets.IsWebSocketRequest)
        {
            context.Response.StatusCode = StatusCodes.Status400BadRequest;
            return;
        }

        var device = Authenticate(context, allowQueryToken: true);
        if (device is null)
        {
            context.Response.StatusCode = StatusCodes.Status401Unauthorized;
            return;
        }

        using var socket = await context.WebSockets.AcceptWebSocketAsync().ConfigureAwait(false);
        lock (_gate)
        {
            _sockets.Add(socket);
        }

        try
        {
            var state = await _stateProvider.GetStateAsync(context.RequestAborted).ConfigureAwait(false);
            await SendAsync(socket, state, context.RequestAborted).ConfigureAwait(false);

            var buffer = new byte[1024];
            while (socket.State == WebSocketState.Open && !context.RequestAborted.IsCancellationRequested)
            {
                var result = await socket.ReceiveAsync(buffer, context.RequestAborted).ConfigureAwait(false);
                if (result.MessageType == WebSocketMessageType.Close)
                {
                    break;
                }
            }
        }
        catch (OperationCanceledException)
        {
        }
        catch (WebSocketException)
        {
        }
        finally
        {
            lock (_gate)
            {
                _sockets.Remove(socket);
            }
        }
    }

    private async Task PushLoopAsync(CancellationToken cancellationToken)
    {
        using var timer = new PeriodicTimer(TimeSpan.FromSeconds(2));
        try
        {
            while (await timer.WaitForNextTickAsync(cancellationToken).ConfigureAwait(false))
            {
                List<WebSocket> sockets;
                lock (_gate)
                {
                    sockets = _sockets.ToList();
                }

                if (sockets.Count == 0)
                {
                    continue;
                }

                var state = await _stateProvider.GetStateAsync(cancellationToken).ConfigureAwait(false);
                foreach (var socket in sockets)
                {
                    if (socket.State != WebSocketState.Open)
                    {
                        continue;
                    }

                    try
                    {
                        await SendAsync(socket, state, cancellationToken).ConfigureAwait(false);
                    }
                    catch (Exception)
                    {
                        lock (_gate)
                        {
                            _sockets.Remove(socket);
                        }
                    }
                }
            }
        }
        catch (OperationCanceledException)
        {
        }
    }

    private static async Task SendAsync(WebSocket socket, PhoneState state, CancellationToken cancellationToken)
    {
        var payload = JsonSerializer.SerializeToUtf8Bytes(state, JsonOptions);
        await socket.SendAsync(payload, WebSocketMessageType.Text, true, cancellationToken).ConfigureAwait(false);
    }

    // ---- Hiflsmittel -----------------------------------------------------
    private PhoneDeviceRecord? Authenticate(HttpContext context, bool allowQueryToken = false)
    {
        var header = context.Request.Headers.Authorization.ToString();
        var token = header.StartsWith("Bearer ", StringComparison.OrdinalIgnoreCase)
            ? header["Bearer ".Length..].Trim()
            : "";

        if (token.Length == 0 && allowQueryToken)
        {
            token = context.Request.Query["token"].ToString();
        }

        if (token.Length == 0)
        {
            return null;
        }

        var hash = HashToken(token);
        lock (_gate)
        {
            var device = _devices.Values.FirstOrDefault(d => FixedEquals(d.TokenHash, hash));
            if (device is not null)
            {
                device.LastSeen = DateTimeOffset.UtcNow;
            }

            return device;
        }
    }

    private void Touch(string deviceId)
    {
        lock (_gate)
        {
            if (_devices.TryGetValue(deviceId, out var device))
            {
                device.LastSeen = DateTimeOffset.UtcNow;
            }
        }
    }

    private void Log(PhoneDeviceRecord device, string action, bool success, string? error)
    {
        var entry = new PhoneActionLogEntry(DateTimeOffset.UtcNow, device.DeviceId, device.Name, action, success, error);
        lock (_gate)
        {
            _log.Enqueue(entry);
            while (_log.Count > 500)
            {
                _log.Dequeue();
            }
        }

        ActionLogged?.Invoke(entry);
    }

    private static async Task FailAsync(HttpContext context, int status, string error)
    {
        context.Response.StatusCode = status;
        await context.Response.WriteAsJsonAsync(new { error }, JsonOptions, context.RequestAborted).ConfigureAwait(false);
    }

    private static async Task ServeEmbeddedAsync(HttpContext context, string resourceName, string contentType)
    {
        var assembly = typeof(PhoneDashboardServer).Assembly;
        await using var stream = assembly.GetManifestResourceStream(resourceName);
        if (stream is null)
        {
            context.Response.StatusCode = StatusCodes.Status404NotFound;
            return;
        }

        context.Response.ContentType = contentType;
        context.Response.Headers.CacheControl = "no-store";
        await stream.CopyToAsync(context.Response.Body, context.RequestAborted).ConfigureAwait(false);
    }

    private static string HashToken(string token)
        => Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(token))).ToLowerInvariant();

    private static bool FixedEquals(string a, string b)
        => CryptographicOperations.FixedTimeEquals(Encoding.UTF8.GetBytes(a), Encoding.UTF8.GetBytes(b));

    public async ValueTask DisposeAsync() => await StopAsync().ConfigureAwait(false);

    private sealed class PairingEntry
    {
        public PairingEntry(DateTimeOffset expiresAt) => ExpiresAt = expiresAt;
        public DateTimeOffset ExpiresAt { get; }
    }

    private sealed class PhoneDeviceRecord
    {
        public PhoneDeviceRecord(string deviceId, string name, string tokenHash, DateTimeOffset createdAt)
        {
            DeviceId = deviceId;
            Name = name;
            TokenHash = tokenHash;
            CreatedAt = createdAt;
            LastSeen = createdAt;
        }

        public string DeviceId { get; }
        public string Name { get; }
        public string TokenHash { get; }
        public DateTimeOffset CreatedAt { get; }
        public DateTimeOffset LastSeen { get; set; }
    }

    internal sealed record PairRequest(string? Code, string? DeviceName);

    internal sealed record ActionRequest(string? Action, bool? Confirm);
}
