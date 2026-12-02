using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using Wallura.Phone;
using Xunit;

namespace Wallura.Phone.Tests;

public class PhoneDashboardTests
{
    private static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web);

    /// <summary>Startet den echten Server auf einem freien Port und räumt ihn wieder auf.</summary>
    private sealed class TestHost : IAsyncDisposable
    {
        public PhoneDashboardServer Server { get; }

        public HttpClient Client { get; }

        private TestHost(PhoneDashboardServer server, HttpClient client)
        {
            Server = server;
            Client = client;
        }

        public static async Task<TestHost> StartAsync(IPhoneActionHandler? handler = null)
        {
            var server = new PhoneDashboardServer(
                new PhoneDashboardOptions { Port = 0, BindAddress = "127.0.0.1", Enabled = true },
                new StaticPhoneStateProvider(SampleState()),
                handler ?? new PhoneActions.AllowlistHandler());

            await server.StartAsync();
            var client = new HttpClient { BaseAddress = new Uri($"http://127.0.0.1:{server.Port}") };
            return new TestHost(server, client);
        }

        public async Task<string> PairAsync()
        {
            var code = Server.CreatePairingCode().Code;
            using var response = await Client.PostAsJsonAsync("/api/pair", new { code, deviceName = "Testhandy" }, Json);
            var body = await response.Content.ReadFromJsonAsync<JsonElement>(Json);
            return body.GetProperty("token").GetString()!;
        }

        public async Task<HttpResponseMessage> SendAsync(HttpMethod method, string path, string? token, object? body = null)
        {
            using var request = new HttpRequestMessage(method, path);
            if (token is not null)
            {
                request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
            }

            if (body is not null)
            {
                request.Content = JsonContent.Create(body);
            }

            return await Client.SendAsync(request);
        }

        public async ValueTask DisposeAsync()
        {
            Client.Dispose();
            await Server.StopAsync();
        }
    }

    private static PhoneState SampleState() => new(
        "Klassisch",
        true,
        "10:46",
        "Dienstag, 2. Dezember",
        new PhoneMedia(true, "Titel", "Künstler", true, 0.4),
        12,
        70,
        "11,2 / 15,9 GB",
        PhoneActions.DefaultShortcuts);

    [Fact]
    public async Task Falscher_Code_Ergibt_401()
    {
        await using var host = await TestHost.StartAsync();
        using var response = await host.SendAsync(HttpMethod.Post, "/api/pair", null,
            new { code = "000000", deviceName = "Test" });

        Assert.Equal(HttpStatusCode.Unauthorized, response.StatusCode);
        var body = await response.Content.ReadFromJsonAsync<JsonElement>(Json);
        Assert.Equal("bad_code", body.GetProperty("error").GetString());
    }

    [Fact]
    public async Task Richtiger_Code_Liefert_Token()
    {
        await using var host = await TestHost.StartAsync();
        var code = host.Server.CreatePairingCode();
        using var response = await host.SendAsync(HttpMethod.Post, "/api/pair", null,
            new { code = code.Code, deviceName = "Testhandy" });

        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var body = await response.Content.ReadFromJsonAsync<JsonElement>(Json);
        Assert.Equal(64, body.GetProperty("token").GetString()!.Length);
        Assert.NotEqual("", body.GetProperty("deviceId").GetString());
        Assert.Single(host.Server.Devices);
    }

    [Fact]
    public async Task Zustand_Ohne_Token_Ergibt_401()
    {
        await using var host = await TestHost.StartAsync();
        using var response = await host.SendAsync(HttpMethod.Get, "/api/state", null);
        Assert.Equal(HttpStatusCode.Unauthorized, response.StatusCode);
    }

    [Fact]
    public async Task Zustand_Mit_Token_Liefert_Json()
    {
        await using var host = await TestHost.StartAsync();
        var token = await host.PairAsync();

        using var response = await host.SendAsync(HttpMethod.Get, "/api/state", token);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var body = await response.Content.ReadFromJsonAsync<JsonElement>(Json);
        Assert.Equal("Klassisch", body.GetProperty("profile").GetString());
        Assert.Equal("Titel", body.GetProperty("media").GetProperty("title").GetString());
        Assert.True(body.GetProperty("shortcuts").GetArrayLength() > 0);
        Assert.False(body.TryGetProperty("token", out _));
    }

    [Fact]
    public async Task Gefaehrliche_Aktion_Braucht_Bestaetigung()
    {
        await using var host = await TestHost.StartAsync();
        var token = await host.PairAsync();

        using var response = await host.SendAsync(HttpMethod.Post, "/api/action", token,
            new { action = "shutdown", confirm = false });

        Assert.Equal(HttpStatusCode.Conflict, response.StatusCode);
        var body = await response.Content.ReadFromJsonAsync<JsonElement>(Json);
        Assert.Equal("confirmation_required", body.GetProperty("error").GetString());
    }

    [Fact]
    public async Task Unbekannte_Aktion_Ergibt_400()
    {
        await using var host = await TestHost.StartAsync();
        var token = await host.PairAsync();

        using var response = await host.SendAsync(HttpMethod.Post, "/api/action", token,
            new { action = "format-c", confirm = true });

        Assert.Equal(HttpStatusCode.BadRequest, response.StatusCode);
    }

    [Fact]
    public async Task Zweite_Aktion_Sofort_Wird_Gebremst()
    {
        await using var host = await TestHost.StartAsync();
        var token = await host.PairAsync();

        using var first = await host.SendAsync(HttpMethod.Post, "/api/action", token, new { action = "lock" });
        Assert.Equal(HttpStatusCode.OK, first.StatusCode);

        using var second = await host.SendAsync(HttpMethod.Post, "/api/action", token, new { action = "lock" });
        Assert.Equal(HttpStatusCode.TooManyRequests, second.StatusCode);
        Assert.Equal(TimeSpan.FromSeconds(2), second.Headers.RetryAfter?.Delta);

        var third = await host.SendAsync(HttpMethod.Post, "/api/action", token, new { action = "lock" });
        Assert.Equal(HttpStatusCode.TooManyRequests, third.StatusCode);
        third.Dispose();
    }

    [Fact]
    public async Task Handy_Startseite_Wird_Ausgeliefert()
    {
        await using var host = await TestHost.StartAsync();
        using var response = await host.Client.GetAsync("/");
        var html = await response.Content.ReadAsStringAsync();

        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        Assert.Contains("Dein Schreibtisch", html);
        Assert.Contains("app.js", html);
    }

    [Fact]
    public async Task Einmalcode_Ist_Nach_Der_Kopplung_Verbraucht()
    {
        await using var host = await TestHost.StartAsync();
        var code = host.Server.CreatePairingCode().Code;

        using var first = await host.SendAsync(HttpMethod.Post, "/api/pair", null, new { code, deviceName = "A" });
        Assert.Equal(HttpStatusCode.OK, first.StatusCode);

        using var second = await host.SendAsync(HttpMethod.Post, "/api/pair", null, new { code, deviceName = "B" });
        Assert.Equal(HttpStatusCode.Unauthorized, second.StatusCode);
    }

    [Fact]
    public async Task Geraet_Laesst_Sich_Widerrufen()
    {
        await using var host = await TestHost.StartAsync();
        var token = await host.PairAsync();
        var device = Assert.Single(host.Server.Devices);

        Assert.True(host.Server.RevokeDevice(device.DeviceId));

        using var response = await host.SendAsync(HttpMethod.Get, "/api/state", token);
        Assert.Equal(HttpStatusCode.Unauthorized, response.StatusCode);
    }

    [Theory]
    [InlineData("127.0.0.1", true)]
    [InlineData("192.168.1.5", true)]
    [InlineData("10.0.0.3", true)]
    [InlineData("172.16.4.4", true)]
    [InlineData("172.31.255.1", true)]
    [InlineData("8.8.8.8", false)]
    [InlineData("172.32.0.1", false)]
    [InlineData("::1", true)]
    [InlineData("fd00::1", true)]
    [InlineData("fe80::1", true)]
    [InlineData("2001:4860::1", false)]
    public void Nur_Lokale_Adressen_Sind_Erlaubt(string address, bool expected)
        => Assert.Equal(expected, PrivateNetwork.IsPrivate(IPAddress.Parse(address)));
}
