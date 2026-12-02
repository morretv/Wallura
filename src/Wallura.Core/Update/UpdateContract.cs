using System.Globalization;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Wallura.Core.Update;

/// <summary>
/// Versionsvergleich exakt wie in der Python-Fassung: die ersten vier Zahlengruppen,
/// mit Nullen aufgefüllt. <c>v3.0.0</c> → (3,0,0,0).
/// </summary>
public static partial class WalluraVersion
{
    [GeneratedRegex(@"\d+", RegexOptions.CultureInvariant)]
    private static partial Regex NumberGroup();

    public static (int Major, int Minor, int Patch, int Build) Parse(string? version)
    {
        var numbers = new int[4];
        if (!string.IsNullOrWhiteSpace(version))
        {
            var matches = NumberGroup().Matches(version);
            for (var i = 0; i < 4 && i < matches.Count; i++)
            {
                if (!int.TryParse(matches[i].Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out numbers[i]))
                {
                    numbers[i] = 0;
                }
            }
        }

        return (numbers[0], numbers[1], numbers[2], numbers[3]);
    }

    public static int Compare(string? left, string? right)
    {
        var a = Parse(left);
        var b = Parse(right);
        return a.CompareTo(b);
    }

    public static bool IsNewer(string? candidate, string? current) => Compare(candidate, current) > 0;
}

public sealed record ReleaseAsset(string Name, string DownloadUrl, string? Digest);

public sealed record UpdateInfo(string Version, string DownloadUrl, string? Digest, string PageUrl, ReleaseAsset Asset);

/// <summary>
/// Fragt das neueste GitHub-Release ab und lädt den Installer. Die Regeln sind bewusst
/// identisch zur Python-Fassung, damit ein 2.x-Client das 3.0-Release akzeptiert und
/// umgekehrt.
/// </summary>
public sealed class UpdateClient
{
    public const string DefaultRepo = "MorreTv/Wallura";
    public const string AssetSuffix = "setup.exe";
    public const string InstallerArguments = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";
    public const long MinimumInstallerBytes = 1_000_000;
    public const string UserAgent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallura";

    private readonly HttpClient _http;

    public UpdateClient(HttpClient? http = null)
    {
        _http = http ?? new HttpClient { Timeout = TimeSpan.FromSeconds(30) };
        if (!_http.DefaultRequestHeaders.UserAgent.Any())
        {
            _http.DefaultRequestHeaders.TryAddWithoutValidation("User-Agent", UserAgent);
        }
        _http.DefaultRequestHeaders.Accept.Add(new MediaTypeWithQualityHeaderValue("application/vnd.github+json"));
    }

    public async Task<UpdateInfo?> CheckAsync(string repo, string currentVersion, CancellationToken cancellationToken = default)
    {
        if (!IsValidRepo(repo))
        {
            throw new ArgumentException("Update-Quelle muss die Form „name/repo“ haben.", nameof(repo));
        }

        var url = $"https://api.github.com/repos/{repo}/releases/latest";
        await using var stream = await _http.GetStreamAsync(url, cancellationToken).ConfigureAwait(false);
        using var document = await JsonDocument.ParseAsync(stream, cancellationToken: cancellationToken).ConfigureAwait(false);
        return ParseRelease(document.RootElement, currentVersion);
    }

    public static bool IsValidRepo(string? repo)
        => !string.IsNullOrWhiteSpace(repo)
           && Regex.IsMatch(repo, @"^[\w.-]+/[\w.-]+$", RegexOptions.CultureInvariant)
           && !repo.StartsWith("DEIN-", StringComparison.OrdinalIgnoreCase);

    /// <summary>
    /// Wertet die Release-Antwort aus. Liefert <c>null</c>, wenn die Version nicht neuer
    /// ist oder kein passendes Setup-Asset existiert.
    /// </summary>
    public static UpdateInfo? ParseRelease(JsonElement release, string currentVersion)
    {
        var tag = release.TryGetProperty("tag_name", out var tagElement) ? tagElement.GetString() ?? "" : "";
        if (!WalluraVersion.IsNewer(tag, currentVersion))
        {
            return null;
        }

        if (!release.TryGetProperty("assets", out var assets) || assets.ValueKind != JsonValueKind.Array)
        {
            return null;
        }

        foreach (var asset in assets.EnumerateArray())
        {
            var name = asset.TryGetProperty("name", out var n) ? n.GetString() ?? "" : "";
            var url = asset.TryGetProperty("browser_download_url", out var u) ? u.GetString() ?? "" : "";
            if (!name.EndsWith(AssetSuffix, StringComparison.OrdinalIgnoreCase))
            {
                continue;
            }

            if (!url.StartsWith("https://github.com/", StringComparison.Ordinal))
            {
                continue;
            }

            var digest = asset.TryGetProperty("digest", out var d) ? d.GetString() : null;
            var page = release.TryGetProperty("html_url", out var p) ? p.GetString() ?? "" : "";
            var version = tag.TrimStart('v', 'V');
            return new UpdateInfo(version, url, string.IsNullOrWhiteSpace(digest) ? null : digest, page,
                new ReleaseAsset(name, url, digest));
        }

        return null;
    }

    /// <summary>Zielpfad wie in der Python-Fassung: <c>update/Wallura-Setup-{version}.exe</c>.</summary>
    public static string TargetPath(string updateDirectory, string version)
        => Path.Combine(updateDirectory, $"Wallura-Setup-{version}.exe");

    public async Task<string> DownloadAsync(
        UpdateInfo info,
        string updateDirectory,
        IProgress<double>? progress = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(info);
        Directory.CreateDirectory(updateDirectory);

        var destination = TargetPath(updateDirectory, info.Version);
        if (File.Exists(destination) && await IsDigestValidAsync(destination, info.Digest, cancellationToken).ConfigureAwait(false))
        {
            return destination;
        }

        var temporary = destination + ".part";
        try
        {
            using var response = await _http.GetAsync(info.DownloadUrl, HttpCompletionOption.ResponseHeadersRead, cancellationToken)
                .ConfigureAwait(false);
            response.EnsureSuccessStatusCode();

            var total = response.Content.Headers.ContentLength ?? 0;
            await using (var source = await response.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false))
            await using (var target = File.Create(temporary))
            {
                var buffer = new byte[1 << 16];
                long done = 0;
                int read;
                while ((read = await source.ReadAsync(buffer, cancellationToken).ConfigureAwait(false)) > 0)
                {
                    await target.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
                    done += read;
                    if (total > 0)
                    {
                        progress?.Report(done * 100.0 / total);
                    }
                }
            }

            var length = new FileInfo(temporary).Length;
            if (length < MinimumInstallerBytes)
            {
                throw new InvalidOperationException("Download beschädigt (Datei zu klein)");
            }

            if (!await IsDigestValidAsync(temporary, info.Digest, cancellationToken).ConfigureAwait(false))
            {
                throw new InvalidOperationException("Download beschädigt (Prüfsumme stimmt nicht)");
            }

            File.Move(temporary, destination, overwrite: true);
            progress?.Report(100);
            return destination;
        }
        catch
        {
            TryDelete(temporary);
            throw;
        }
    }

    /// <summary>Wahr, wenn keine Prüfsumme vorliegt oder sie übereinstimmt (GitHub liefert nicht immer eine).</summary>
    public static async Task<bool> IsDigestValidAsync(string path, string? digest, CancellationToken cancellationToken = default)
    {
        if (string.IsNullOrWhiteSpace(digest) || !digest.StartsWith("sha256:", StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }

        await using var stream = File.OpenRead(path);
        var hash = await SHA256.HashDataAsync(stream, cancellationToken).ConfigureAwait(false);
        var actual = Convert.ToHexString(hash);
        return string.Equals(actual, digest[7..], StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>Löscht halbe Downloads und Installer, die nicht neuer als die laufende Version sind.</summary>
    public static void CleanupOldInstallers(string updateDirectory, string currentVersion)
    {
        if (!Directory.Exists(updateDirectory))
        {
            return;
        }

        foreach (var file in Directory.EnumerateFiles(updateDirectory))
        {
            try
            {
                if (file.EndsWith(".part", StringComparison.OrdinalIgnoreCase))
                {
                    TryDelete(file);
                    continue;
                }

                var match = Regex.Match(Path.GetFileName(file), @"Setup-([\d.]+)\.exe$", RegexOptions.IgnoreCase);
                if (match.Success && !WalluraVersion.IsNewer(match.Groups[1].Value, currentVersion))
                {
                    TryDelete(file);
                }
            }
            catch (IOException)
            {
                // Datei ist gesperrt – beim nächsten Start erneut versuchen.
            }
            catch (UnauthorizedAccessException)
            {
            }
        }
    }

    private static void TryDelete(string path)
    {
        try
        {
            File.Delete(path);
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }
}
