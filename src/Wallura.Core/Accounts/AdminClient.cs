using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Wallura.Core.Accounts;

public sealed class CloudException : Exception
{
    public CloudException(HttpStatusCode status, string? code, string message) : base(message)
    {
        Status = status;
        Code = code;
    }

    public HttpStatusCode Status { get; }
    public string? Code { get; }
    public bool IsUnauthorized => Status == HttpStatusCode.Unauthorized;
}

/// <summary>Speichert das Admin-Token. Auf Windows DPAPI (<c>CurrentUser</c>), sonst nur im Speicher.</summary>
public interface ISecretStore
{
    string Load();
    void Save(string token);
    void Clear();
}

public sealed class InMemorySecretStore : ISecretStore
{
    private string _value = "";
    public string Load() => _value;
    public void Save(string token) => _value = token;
    public void Clear() => _value = "";
}

public sealed record DeviceEntry(
    string Name, string Device, string Platform, string Version, string LastSeen, bool Premium, bool Locked);

public sealed record UserEntry(string Name, bool Premium, bool Locked, IReadOnlyList<string> Devices);

public sealed record AccountStatus(bool Premium, bool Locked, string Role);

/// <summary>
/// Client für den Wallura-Kontenserver. Authentifizierte Anfragen laufen nur über HTTPS
/// und immer mit Zertifikatsprüfung; es gibt keinen Schalter, der sie abschaltet.
/// </summary>
public sealed class AdminClient : IDisposable
{
    public const string DefaultBaseUrl = "https://wallura-konten-1jomkz.freebuff.site";
    public static readonly TimeSpan TokenLifetime = TimeSpan.FromDays(30);

    private readonly HttpClient _http;
    private readonly ISecretStore _store;
    private readonly bool _ownsHttp;

    public AdminClient(string baseUrl, ISecretStore store, HttpClient? http = null)
    {
        BaseUrl = NormalizeBase(baseUrl);
        _store = store;
        _ownsHttp = http is null;
        _http = http ?? new HttpClient { Timeout = TimeSpan.FromSeconds(20) };
        _http.DefaultRequestHeaders.TryAddWithoutValidation("User-Agent", "Wallura/3.0 (Windows)");
        _http.DefaultRequestHeaders.Accept.Add(new MediaTypeWithQualityHeaderValue("application/json"));
    }

    public string BaseUrl { get; }

    public string? Token => string.IsNullOrWhiteSpace(_store.Load()) ? null : _store.Load();

    public bool IsSignedIn => Token is not null;

    public static string NormalizeBase(string baseUrl)
    {
        if (!Uri.TryCreate(baseUrl?.Trim(), UriKind.Absolute, out var uri) || uri.Scheme != Uri.UriSchemeHttps)
        {
            throw new ArgumentException("Der Kontenserver muss über HTTPS erreichbar sein.", nameof(baseUrl));
        }

        return uri.GetLeftPart(UriPartial.Path).TrimEnd('/');
    }

    // ---- Konto (öffentlich) ---------------------------------------------
    public async Task<AccountStatus> GetStatusAsync(string name, string? device = null, CancellationToken ct = default)
    {
        var url = $"{BaseUrl}/api/status?name={Uri.EscapeDataString(name)}";
        if (!string.IsNullOrWhiteSpace(device))
        {
            url += $"&device={Uri.EscapeDataString(device)}";
        }

        using var response = await _http.GetAsync(url, ct).ConfigureAwait(false);
        var json = await ReadJsonAsync(response, ct).ConfigureAwait(false);
        return new AccountStatus(JsonBool(json, "premium"), JsonBool(json, "locked"), JsonStr(json, "role", "user"));
    }

    /// <summary>Anmeldung an einem normalen Wallura-Konto (nicht Admin).</summary>
    public async Task<string> AccountLoginAsync(string name, string password, CancellationToken ct = default)
    {
        var json = await PostAsync("/api/auth/login", new JsonObject
        {
            ["name"] = name,
            ["password"] = password,
        }, authenticated: false, ct).ConfigureAwait(false);
        return JsonStr(json, "token", "");
    }

    /// <summary>Legt ein normales Wallura-Konto an.</summary>
    public async Task<string> AccountRegisterAsync(string name, string password, CancellationToken ct = default)
    {
        var json = await PostAsync("/api/auth/register", new JsonObject
        {
            ["name"] = name,
            ["password"] = password,
        }, authenticated: false, ct).ConfigureAwait(false);
        return JsonStr(json, "token", "");
    }

    public async Task ReportDeviceAsync(string name, string device, string platform, string version, CancellationToken ct = default)
    {
        await PostAsync("/api/register", new JsonObject
        {
            ["name"] = name,
            ["device"] = device,
            ["platform"] = platform,
            ["version"] = version,
        }, authenticated: false, ct).ConfigureAwait(false);
    }

    // ---- Admin ----------------------------------------------------------
    /// <summary>
    /// Anmeldung als Administrator. Der Name wird bewusst mitgeschickt, die Entscheidung
    /// trifft aber der Server; ein fremder Name liefert dieselbe 401 wie ein falsches Passwort.
    /// </summary>
    public async Task<string> LoginAsync(string name, string password, CancellationToken ct = default)
    {
        var json = await PostAsync("/api/admin/login", new JsonObject
        {
            ["name"] = name,
            ["password"] = password,
        }, authenticated: false, ct).ConfigureAwait(false);

        var token = JsonStr(json, "token", "");
        if (token.Length == 0)
        {
            throw new CloudException(HttpStatusCode.Unauthorized, "bad_credentials", "Anmeldung fehlgeschlagen.");
        }

        _store.Save(token);
        return token;
    }

    public async Task LogoutAsync(CancellationToken ct = default)
    {
        try
        {
            if (IsSignedIn)
            {
                await PostAsync("/api/admin/logout", new JsonObject(), authenticated: true, ct).ConfigureAwait(false);
            }
        }
        catch (CloudException)
        {
            // Token war schon ungültig – lokal trotzdem löschen.
        }
        finally
        {
            _store.Clear();
        }
    }

    public async Task<bool> CheckAsync(CancellationToken ct = default)
    {
        if (!IsSignedIn)
        {
            return false;
        }

        try
        {
            await GetAsync("/api/admin/me", ct).ConfigureAwait(false);
            return true;
        }
        catch (CloudException ex) when (ex.IsUnauthorized)
        {
            _store.Clear();
            return false;
        }
    }

    public async Task<IReadOnlyList<DeviceEntry>> GetAccountsAsync(CancellationToken ct = default)
    {
        var json = await GetAsync("/api/admin/accounts", ct).ConfigureAwait(false);
        var list = new List<DeviceEntry>();
        foreach (var item in ArrayOf(json, "accounts"))
        {
            list.Add(new DeviceEntry(
                JsonStr(item, "name", ""),
                JsonStr(item, "device", ""),
                JsonStr(item, "platform", ""),
                JsonStr(item, "version", ""),
                JsonStr(item, "last_seen", JsonStr(item, "lastSeen", "")),
                JsonBool(item, "premium"),
                JsonBool(item, "locked")));
        }

        return list;
    }

    public async Task<IReadOnlyList<UserEntry>> GetUsersAsync(CancellationToken ct = default)
    {
        var json = await GetAsync("/api/admin/users", ct).ConfigureAwait(false);
        var list = new List<UserEntry>();
        foreach (var item in ArrayOf(json, "users"))
        {
            var devices = new List<string>();
            if (item["devices"] is JsonArray array)
            {
                foreach (var device in array)
                {
                    if (device is JsonValue value && value.TryGetValue<string>(out var name))
                    {
                        devices.Add(name);
                    }
                    else if (device is JsonObject obj)
                    {
                        devices.Add(JsonStr(obj, "device", JsonStr(obj, "name", "")));
                    }
                }
            }

            list.Add(new UserEntry(JsonStr(item, "name", ""), JsonBool(item, "premium"),
                JsonBool(item, "locked"), devices));
        }

        return list;
    }

    public Task SetPremiumAsync(string name, bool premium, CancellationToken ct = default)
        => PostAsync("/api/admin/premium", new JsonObject { ["name"] = name, ["premium"] = premium }, true, ct);

    public Task SetLockedAsync(string name, bool locked, CancellationToken ct = default)
        => PostAsync("/api/admin/lock", new JsonObject { ["name"] = name, ["locked"] = locked }, true, ct);

    public Task DeleteAccountAsync(string name, CancellationToken ct = default)
        => PostAsync("/api/admin/delete", new JsonObject { ["name"] = name }, true, ct);

    public Task ResetPasswordAsync(string name, string password, CancellationToken ct = default)
        => PostAsync("/api/admin/password", new JsonObject { ["name"] = name, ["password"] = password }, true, ct);

    public Task RemoveDeviceAsync(string name, string device, CancellationToken ct = default)
        => PostAsync("/api/admin/devices/remove", new JsonObject { ["name"] = name, ["device"] = device }, true, ct);

    public Task RevokeAllTokensAsync(bool includeSessions = false, CancellationToken ct = default)
        => PostAsync("/api/admin/tokens/revoke", new JsonObject { ["sessions"] = includeSessions }, true, ct);

    public Task ChangeOwnPasswordAsync(string oldPassword, string newPassword, CancellationToken ct = default)
        => PostAsync("/api/admin/password/self", new JsonObject { ["old"] = oldPassword, ["new"] = newPassword }, true, ct);

    // ---- Transport ------------------------------------------------------
    private async Task<JsonObject> GetAsync(string path, CancellationToken ct)
    {
        using var request = new HttpRequestMessage(HttpMethod.Get, BaseUrl + path);
        Authorize(request);
        using var response = await _http.SendAsync(request, ct).ConfigureAwait(false);
        return await ReadJsonAsync(response, ct).ConfigureAwait(false);
    }

    private async Task<JsonObject> PostAsync(string path, JsonObject body, bool authenticated, CancellationToken ct)
    {
        using var request = new HttpRequestMessage(HttpMethod.Post, BaseUrl + path)
        {
            Content = JsonContent.Create(body),
        };
        if (authenticated)
        {
            Authorize(request);
        }

        using var response = await _http.SendAsync(request, ct).ConfigureAwait(false);
        return await ReadJsonAsync(response, ct).ConfigureAwait(false);
    }

    private void Authorize(HttpRequestMessage request)
    {
        var token = Token ?? throw new CloudException(HttpStatusCode.Unauthorized, "unauthorized",
            "Nicht als Administrator angemeldet.");
        request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
    }

    private static async Task<JsonObject> ReadJsonAsync(HttpResponseMessage response, CancellationToken ct)
    {
        var text = await response.Content.ReadAsStringAsync(ct).ConfigureAwait(false);
        JsonObject json;
        try
        {
            json = (text.Length == 0 ? new JsonObject() : JsonNode.Parse(text) as JsonObject) ?? new JsonObject();
        }
        catch (JsonException)
        {
            json = new JsonObject();
        }

        if (!response.IsSuccessStatusCode)
        {
            var code = json["error"]?.GetValue<string>();
            var message = code switch
            {
                "bad_credentials" => "Name oder Passwort stimmt nicht.",
                "too_many_attempts" => "Zu viele Fehlversuche. Bitte später erneut versuchen.",
                "admin_not_configured" => "Der Server hat kein Admin-Passwort eingerichtet.",
                "reserved_name" => "Dieser Name ist reserviert.",
                "name_taken" or "name_exists" => "Dieser Name ist schon vergeben.",
                "weak_password" => "Das Passwort ist zu kurz.",
                "unauthorized" => "Nicht als Administrator angemeldet.",
                _ => $"Server antwortete mit {(int)response.StatusCode}.",
            };
            throw new CloudException(response.StatusCode, code, message);
        }

        return json;
    }

    private static IEnumerable<JsonObject> ArrayOf(JsonObject root, string key)
    {
        if (root[key] is not JsonArray array)
        {
            yield break;
        }

        foreach (var node in array)
        {
            if (node is JsonObject obj)
            {
                yield return obj;
            }
        }
    }

    private static string JsonStr(JsonObject obj, string key, string fallback)
        => obj[key] is JsonValue value && value.TryGetValue<string>(out var s) ? s : fallback;

    private static bool JsonBool(JsonObject obj, string key)
        => obj[key] is JsonValue value && value.TryGetValue<bool>(out var b) && b;

    public void Dispose()
    {
        if (_ownsHttp)
        {
            _http.Dispose();
        }
    }
}
