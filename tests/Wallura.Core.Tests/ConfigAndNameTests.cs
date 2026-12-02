using System.Text.Json.Nodes;
using Wallura.Core.Accounts;
using Wallura.Core.Config;
using Xunit;

namespace Wallura.Core.Tests;

public class ConfigAndNameTests
{
    [Fact]
    public void Unbekannte_Schluessel_Bleiben_Erhalten()
    {
        const string json = """
        {
          "volume": 42,
          "zukunft": { "wert": 7 },
          "items": [ { "id": "a", "src": "C:/videos/a.mp4", "title": "A", "kind": "local", "eigen": true } ],
          "schema": 3
        }
        """;

        var config = WalluraConfig.FromJson(json);
        var file = Path.Combine(Path.GetTempPath(), "wallura-config-" + Guid.NewGuid().ToString("N") + ".json");
        config.Save(file);
        try
        {
            var root = JsonNode.Parse(File.ReadAllText(file))!.AsObject();
            Assert.Equal(7, root["zukunft"]!["wert"]!.GetValue<int>());
            Assert.Equal(42, root["volume"]!.GetValue<int>());
            Assert.True(root["items"]![0]!["eigen"]!.GetValue<bool>());
            Assert.Equal("A", root["items"]![0]!["title"]!.GetValue<string>());
        }
        finally
        {
            File.Delete(file);
        }
    }

    [Fact]
    public void Alte_Monitorzuordnung_Wird_Migriert()
    {
        var config = WalluraConfig.FromJson("""{"current": "abc", "assign": {}}""");
        Assert.Equal("abc", config.Assign[0]);
    }

    [Fact]
    public void Alter_Cloud_Token_Wird_Entfernt()
    {
        var config = WalluraConfig.FromJson("""{"cloud_token": "geheim", "schema": 1}""");
        var file = Path.Combine(Path.GetTempPath(), "wallura-config-" + Guid.NewGuid().ToString("N") + ".json");
        config.Save(file);
        try
        {
            var root = JsonNode.Parse(File.ReadAllText(file))!.AsObject();
            Assert.Null(root["cloud_token"]);
            Assert.Equal(3, root["schema"]!.GetValue<int>());
        }
        finally
        {
            File.Delete(file);
        }
    }

    [Fact]
    public void Kaputte_Werte_Werden_Repariert()
    {
        var config = WalluraConfig.FromJson("""{"volume": 999, "fit": "quatsch", "appearance": "Neon"}""");
        Assert.Equal(100, config.Volume);
        Assert.Equal("cover", config.Fit);
        Assert.Equal("Glas", config.Appearance);
    }

    [Fact]
    public void Bibliothek_Ignoriert_Eintraege_Ohne_Id_Oder_Quelle()
    {
        var config = WalluraConfig.FromJson("""{"items": [{"id":"a"},{"src":"x"},{"id":"b","src":"x"}]}""");
        Assert.Single(config.Items);
        Assert.Equal("b", config.Items[0].Id);
    }

    [Fact]
    public void Administrator_Ist_Nur_Morretv()
    {
        Assert.True(NameRules.IsAdminName("MorreTv"));
        Assert.True(NameRules.IsAdminName("morre.tv"));
        Assert.True(NameRules.IsAdminName("MORRE_TV"));
        Assert.False(NameRules.IsAdminName("Morre"));
        Assert.False(NameRules.IsAdminName(null));
    }

    [Theory]
    [InlineData("Morre.Tv")]
    [InlineData("morre_tv")]
    [InlineData("MORRETV")]
    [InlineData("  Morre Tv  ")]
    [InlineData("ＭｏｒｒｅＴｖ")]
    [InlineData("admin")]
    [InlineData("R.O.O.T")]
    [InlineData("Wallura")]
    [InlineData("Support")]
    public void Reservierte_Namen_Werden_Erkannt(string name)
        => Assert.True(NameRules.IsReserved(name));

    [Fact]
    public void Normale_Namen_Sind_Frei()
    {
        Assert.False(NameRules.IsReserved("Mauro"));
        Assert.False(NameRules.IsReserved("Morretv2"));
        Assert.Equal("", NameRules.Normalize(null));
    }

    [Fact]
    public void Lokale_Rollen_Werden_Herabgestuft()
    {
        var json = JsonNode.Parse("""
        {"accounts":[{"name":"Admin","role":"admin"},{"name":"MorreTv","role":"admin"},{"name":"Mauro","role":"user"}]}
        """);

        var changed = LocalAccounts.DowngradeRoles(json);

        Assert.Equal(2, changed);
        Assert.All(json!["accounts"]!.AsArray(), node => Assert.Equal("user", node!["role"]!.GetValue<string>()));
    }

    [Fact]
    public void Kontenserver_Muss_Https_Sein()
    {
        Assert.Throws<ArgumentException>(() => AdminClient.NormalizeBase("http://wallura.example"));
        Assert.Equal("https://wallura.example", AdminClient.NormalizeBase("https://wallura.example/"));
    }
}
