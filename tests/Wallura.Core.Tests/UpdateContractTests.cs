using System.Text.Json;
using Wallura.Core.Update;
using Xunit;

namespace Wallura.Core.Tests;

public class UpdateContractTests
{
    private const string SampleRelease = """
    {
      "tag_name": "v3.0.0",
      "html_url": "https://github.com/morretv/Wallura/releases/tag/v3.0.0",
      "assets": [
        { "name": "Wallura.apk", "browser_download_url": "https://github.com/morretv/Wallura/releases/download/v3.0.0/Wallura.apk" },
        { "name": "Wallura-Setup.exe", "browser_download_url": "https://github.com/morretv/Wallura/releases/download/v3.0.0/Wallura-Setup.exe", "digest": "sha256:abc" }
      ]
    }
    """;

    private static UpdateInfo? Parse(string json, string current)
        => UpdateClient.ParseRelease(JsonDocument.Parse(json).RootElement, current);

    [Theory]
    [InlineData("3.0.0", "2.3.0", true)]
    [InlineData("3.0.0", "3.0.0", false)]
    [InlineData("3.0.1", "3.0.0", true)]
    [InlineData("v2.10.0", "2.9.9", true)]
    [InlineData("2.9.9", "2.10.0", false)]
    [InlineData("", "1.0.0", false)]
    [InlineData("3.0", "2.3.0", true)]
    [InlineData("3.0.0.1", "3.0.0", true)]
    public void Versionsvergleich_Wie_Python(string candidate, string current, bool newer)
        => Assert.Equal(newer, WalluraVersion.IsNewer(candidate, current));

    [Fact]
    public void Version_Wird_In_Vier_Zahlengruppen_Zerlegt()
    {
        Assert.Equal((3, 0, 0, 0), WalluraVersion.Parse("v3.0.0"));
        Assert.Equal((2, 10, 1, 4), WalluraVersion.Parse("release-2.10.1.4-beta"));
        Assert.Equal((0, 0, 0, 0), WalluraVersion.Parse(null));
    }

    [Fact]
    public void Release_Liefert_Setup_Asset()
    {
        var info = Parse(SampleRelease, "2.3.0");

        Assert.NotNull(info);
        Assert.Equal("3.0.0", info!.Version);
        Assert.Equal("Wallura-Setup.exe", info.Asset.Name);
        Assert.Equal("sha256:abc", info.Digest);
        Assert.StartsWith("https://github.com/", info.DownloadUrl);
    }

    [Fact]
    public void Kein_Update_Wenn_Version_Nicht_Neuer()
        => Assert.Null(Parse(SampleRelease, "3.0.0"));

    [Fact]
    public void Asset_Muss_Auf_Setup_Exe_Enden_Und_Von_Github_Sein()
    {
        const string json = """
        {
          "tag_name": "v3.0.0",
          "assets": [
            { "name": "Wallura-Setup.exe", "browser_download_url": "https://example.com/Wallura-Setup.exe" },
            { "name": "Wallura.apk", "browser_download_url": "https://github.com/x/y/Wallura.apk" }
          ]
        }
        """;

        Assert.Null(Parse(json, "2.3.0"));
    }

    [Fact]
    public void Vorabversion_Mit_Zahl_gilt_Als_Neuer_als_Die_Basis()
    {
        // Genau das Verhalten der Python-Fassung: Zahlen werden extrahiert,
        // v3.0.0-rc1 ergibt (3,0,0,1) und ist damit neuer als 3.0.0.
        Assert.True(WalluraVersion.IsNewer("v3.0.0-rc1", "3.0.0"));
        Assert.Equal((3, 0, 0, 1), WalluraVersion.Parse("v3.0.0-rc1"));
    }

    [Theory]
    [InlineData("MorreTv/Wallura", true)]
    [InlineData("morretv/wallura", true)]
    [InlineData("DEIN-NAME/repo", false)]
    [InlineData("kaputt", false)]
    [InlineData("", false)]
    public void Repo_Format_Wird_Geprueft(string repo, bool valid)
        => Assert.Equal(valid, UpdateClient.IsValidRepo(repo));

    [Fact]
    public void Zieldatei_Und_Argumente_Entsprechen_Dem_Alten_Updater()
    {
        Assert.Equal("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART", UpdateClient.InstallerArguments);
        Assert.Equal(1_000_000, UpdateClient.MinimumInstallerBytes);
        Assert.Equal("Wallura-Setup-3.0.0.exe",
            Path.GetFileName(UpdateClient.TargetPath("/tmp/update", "3.0.0")));
    }

    [Fact]
    public void Alte_Installer_Werden_Aufgeraeumt()
    {
        var directory = Path.Combine(Path.GetTempPath(), "wallura-update-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(directory);
        try
        {
            File.WriteAllText(Path.Combine(directory, "Wallura-Setup-2.3.0.exe"), "alt");
            File.WriteAllText(Path.Combine(directory, "Wallura-Setup-3.0.0.exe"), "neu");
            File.WriteAllText(Path.Combine(directory, "Wallura-Setup-3.1.0.exe"), "zukunft");
            File.WriteAllText(Path.Combine(directory, "Wallura-Setup-3.0.0.exe.part"), "halb");

            UpdateClient.CleanupOldInstallers(directory, "3.0.0");

            // Wie in Python: alles bis einschließlich der laufenden Version wird gelöscht,
            // nur ein echt neuerer Installer bleibt liegen.
            Assert.False(File.Exists(Path.Combine(directory, "Wallura-Setup-2.3.0.exe")));
            Assert.False(File.Exists(Path.Combine(directory, "Wallura-Setup-3.0.0.exe.part")));
            Assert.False(File.Exists(Path.Combine(directory, "Wallura-Setup-3.0.0.exe")));
            Assert.True(File.Exists(Path.Combine(directory, "Wallura-Setup-3.1.0.exe")));
        }
        finally
        {
            Directory.Delete(directory, recursive: true);
        }
    }
}
