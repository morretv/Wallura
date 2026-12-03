using System.Diagnostics;
using System.IO;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Windows;
using Microsoft.Win32;
using Wallura.App.Interop;
using Wallura.Core.Accounts;
using Wallura.Core.Config;
using Wallura.Core.Layout;
using Wallura.Core.Update;
using Wallura.Phone;

namespace Wallura.App.Services;

/// <summary>
/// Alles, was die Oberfläche braucht: Pfade, Einstellungen, Bibliothek, Wallpaper,
/// Konten, Updates, Handy-Dashboard. Wird einmal erzeugt und übergeben.
/// </summary>
public sealed class AppServices : IDisposable
{
    public const string AppName = "Wallura";
    public const string Version = "3.0.0";

    private readonly HttpClient _http = new();
    private readonly object _saveGate = new();
    private readonly TaskbarController _taskbar;
    private readonly CancellationTokenSource _background = new();

    private DateTime _lastRotate = DateTime.UtcNow;
    private DateTime _lastWallpaperStart = DateTime.MinValue;
    private PhoneDashboardServer? _phone;

    private AppServices(string dataDirectory)
    {
        DataDirectory = dataDirectory;
        ConfigPath = Path.Combine(dataDirectory, "config.json");
        AccountsPath = Path.Combine(dataDirectory, "accounts.json");
        ErrorLogPath = Path.Combine(dataDirectory, "error.log");
        LibraryDirectory = Path.Combine(dataDirectory, "downloads");
        ThumbDirectory = Path.Combine(dataDirectory, "thumbs");
        ToolsDirectory = Path.Combine(dataDirectory, "tools");
        UpdateDirectory = Path.Combine(dataDirectory, "update");
        SessionPath = Path.Combine(dataDirectory, "session.json");

        Directory.CreateDirectory(DataDirectory);
        Directory.CreateDirectory(LibraryDirectory);
        Directory.CreateDirectory(ThumbDirectory);
        Directory.CreateDirectory(UpdateDirectory);

        Config = WalluraConfig.Load(ConfigPath);
        Media = new MediaWatcher();
        Status = new SystemStatus(Media);
        Wallpaper = new MpvWallpaper(ToolsDirectory, DataDirectory);
        Clipboard = new ClipboardHistory();
        Updates = new UpdateClient(_http);
        Admin = new AdminClient(AdminClient.DefaultBaseUrl, new ConfigSecretStore(this));
        _taskbar = new TaskbarController(Path.Combine(DataDirectory, "taskbar_state.txt"));
    }

    public string DataDirectory { get; }
    public string ConfigPath { get; }
    public string AccountsPath { get; }
    public string ErrorLogPath { get; }
    public string LibraryDirectory { get; }
    public string ThumbDirectory { get; }
    public string ToolsDirectory { get; }
    public string UpdateDirectory { get; }
    public string SessionPath { get; }

    public WalluraConfig Config { get; }
    public MediaWatcher Media { get; }
    public SystemStatus Status { get; }
    public MpvWallpaper Wallpaper { get; }
    public ClipboardHistory Clipboard { get; }
    public UpdateClient Updates { get; }
    public AdminClient Admin { get; }

    public UpdateInfo? PendingUpdate { get; private set; }

    /// <summary>Wahr, wenn der Server die Admin-Anmeldung bestätigt hat.</summary>
    public bool IsAdmin { get; private set; }

    public bool TaskbarHidden => _taskbar.Hidden;

    public event Action? Changed;
    public event Action<string>? StatusMessage;

    public static AppServices Create()
    {
        var appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
        var dataDirectory = Environment.GetEnvironmentVariable("WALLURA_DATA_DIR");
        if (string.IsNullOrWhiteSpace(dataDirectory))
        {
            dataDirectory = Path.Combine(appData, AppName);
            MigrateOldDirectory(Path.Combine(appData, "LiveWall"), dataDirectory);
        }

        var services = new AppServices(dataDirectory);
        services.Migrate();
        return services;
    }

    private static void MigrateOldDirectory(string oldDirectory, string newDirectory)
    {
        try
        {
            if (Directory.Exists(oldDirectory) && !Directory.Exists(newDirectory))
            {
                Directory.Move(oldDirectory, newDirectory);
            }
        }
        catch (Exception)
        {
            // Wenn es nicht geht, startet Wallura mit einem frischen Ordner.
        }
    }

    private void Migrate()
    {
        // Alte Pfade (%APPDATA%\LiveWall) auf den neuen Ordner umbiegen.
        var oldRoot = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "LiveWall");
        var repointed = false;
        foreach (var entry in Config.Items)
        {
            if (entry.Src.StartsWith(oldRoot, StringComparison.OrdinalIgnoreCase))
            {
                entry.Raw["src"] = DataDirectory + entry.Src[oldRoot.Length..];
                repointed = true;
            }
        }

        // Rollen aus Dateien werden nie übernommen.
        LocalAccounts.MigrateFile(AccountsPath);

        if (repointed || Config.Root["schema"] is null)
        {
            SaveConfig();
        }

        // Ein Absturz mit ausgeblendeter Taskleiste darf nicht bleiben.
        _taskbar.RestoreAfterCrash();

        if (Config.ClipboardHistoryEnabled)
        {
            Clipboard.Enable();
        }
    }

    // ---- Speichern -------------------------------------------------------
    public void SaveConfig()
    {
        lock (_saveGate)
        {
            try
            {
                Config.Save(ConfigPath);
            }
            catch (Exception ex)
            {
                Log("Config speichern", ex);
                StatusMessage?.Invoke("Einstellungen konnten nicht gespeichert werden.");
            }
        }
    }

    public void NotifyChanged() => Changed?.Invoke();

    public void Say(string message) => StatusMessage?.Invoke(message);

    // ---- Log -------------------------------------------------------------
    public void Log(string context, Exception exception)
    {
        try
        {
            // Einfache Rotation, damit error.log nicht unbegrenzt wächst.
            var info = new FileInfo(ErrorLogPath);
            if (info.Exists && info.Length > 1_000_000)
            {
                File.Move(ErrorLogPath, ErrorLogPath + ".1", overwrite: true);
            }

            File.AppendAllText(ErrorLogPath,
                $"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {context}: {exception}{Environment.NewLine}");
        }
        catch (Exception)
        {
        }
    }

    /// <summary>Schreibt eine Meldung ohne Exception ins Fehlerprotokoll.</summary>
    public void LogMessage(string context, string message)
    {
        try
        {
            var info = new FileInfo(ErrorLogPath);
            if (info.Exists && info.Length > 1_000_000)
            {
                File.Move(ErrorLogPath, ErrorLogPath + ".1", overwrite: true);
            }

            File.AppendAllText(ErrorLogPath,
                $"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {context}: {message}{Environment.NewLine}");
        }
        catch (Exception)
        {
        }
    }

    // ---- Bibliothek ------------------------------------------------------
    public string ThumbPath(string id) => Path.Combine(ThumbDirectory, id + ".jpg");

    public async Task<int> ImportFilesAsync(IEnumerable<string> paths)
    {
        var added = 0;
        foreach (var path in paths)
        {
            if (!File.Exists(path))
            {
                continue;
            }

            var id = Guid.NewGuid().ToString("N")[..12];
            var kind = WalluraConfig.DetectKind(path);
            var entry = new LibraryEntry(id, path, kind, Path.GetFileNameWithoutExtension(path), new JsonObject
            {
                ["id"] = id,
                ["src"] = path,
                ["kind"] = kind,
                ["title"] = Path.GetFileNameWithoutExtension(path),
                ["added"] = DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
            });

            Config.Root["items"]!.AsArray().Add(entry.Raw);
            Config.Items.Add(entry);
            added++;
            await TryCreateThumbnailAsync(entry);
        }

        if (added > 0)
        {
            SaveConfig();
            NotifyChanged();
            Say(added == 1 ? "Wallpaper hinzugefügt." : $"{added} Wallpaper hinzugefügt.");
        }

        return added;
    }

    /// <summary>Lädt einen Link mit yt-dlp herunter (wie die Python-Fassung).</summary>
    public async Task<string?> DownloadLinkAsync(string url, IProgress<string>? progress = null)
    {
        var ytDlp = FindTool("yt-dlp.exe");
        if (ytDlp is null)
        {
            Say("yt-dlp fehlt. Bitte in den Einstellungen die Tools installieren.");
            return null;
        }

        var output = Path.Combine(LibraryDirectory, "%(title).80s.%(ext)s");
        var startInfo = new ProcessStartInfo(ytDlp)
        {
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            CreateNoWindow = true,
            Arguments = string.Join(' ',
                "--no-playlist",
                "-f", "\"bv*[height<=1080]+ba/b[height<=1080]\"",
                "--merge-output-format", "mp4",
                "-o", $"\"{output}\"",
                "--print", "after_move:filepath",
                $"\"{url}\""),
        };

        try
        {
            using var process = Process.Start(startInfo);
            if (process is null)
            {
                return null;
            }

            var stdout = await process.StandardOutput.ReadToEndAsync();
            var stderr = await process.StandardError.ReadToEndAsync();
            await process.WaitForExitAsync();

            if (process.ExitCode != 0)
            {
                Log("yt-dlp", new InvalidOperationException(stderr.Length > 500 ? stderr[..500] : stderr));
                Say("Der Link konnte nicht geladen werden.");
                return null;
            }

            var path = stdout
                .Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
                .LastOrDefault(line => File.Exists(line));

            if (path is null)
            {
                Say("yt-dlp hat keine Datei gemeldet.");
                return null;
            }

            await ImportFilesAsync(new[] { path });
            return path;
        }
        catch (Exception ex)
        {
            Log("Link laden", ex);
            Say("Der Link konnte nicht geladen werden.");
            return null;
        }
    }

    private async Task TryCreateThumbnailAsync(LibraryEntry entry)
    {
        var ffmpeg = FindTool("ffmpeg.exe") ?? FindTool("ffmpeg");
        if (ffmpeg is null || entry.Kind == "youtube")
        {
            return;
        }

        var target = ThumbPath(entry.Id);
        if (File.Exists(target))
        {
            return;
        }

        try
        {
            var startInfo = new ProcessStartInfo(ffmpeg)
            {
                UseShellExecute = false,
                CreateNoWindow = true,
                Arguments = $"-y -ss 3 -i \"{entry.Src}\" -frames:v 1 -vf \"scale=480:-1\" \"{target}\"",
            };
            using var process = Process.Start(startInfo);
            if (process is null)
            {
                return;
            }

            await process.WaitForExitAsync();
        }
        catch (Exception ex)
        {
            Log("Vorschaubild", ex);
        }
    }

    public string? FindTool(string name)
    {
        foreach (var directory in new[] { ToolsDirectory, Path.Combine(AppContext.BaseDirectory, "tools") })
        {
            var candidate = Path.Combine(directory, name);
            if (File.Exists(candidate))
            {
                return candidate;
            }
        }

        var path = Environment.GetEnvironmentVariable("PATH") ?? "";
        foreach (var directory in path.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries))
        {
            try
            {
                var candidate = Path.Combine(directory, name);
                if (File.Exists(candidate))
                {
                    return candidate;
                }
            }
            catch (Exception)
            {
            }
        }

        return null;
    }

    public void RemoveItem(string id)
    {
        var entry = Config.Items.FirstOrDefault(i => i.Id == id);
        if (entry is null)
        {
            return;
        }

        Config.Items.Remove(entry);
        if (Config.Root["items"] is JsonArray array)
        {
            var node = array.FirstOrDefault(n => Json.Str(n as JsonObject ?? new JsonObject(), "id", "") == id);
            if (node is not null)
            {
                array.Remove(node);
            }
        }

        foreach (var monitor in Config.Assign.Where(p => p.Value == id).Select(p => p.Key).ToList())
        {
            Config.Assign.Remove(monitor);
        }

        try
        {
            File.Delete(ThumbPath(id));
        }
        catch (Exception)
        {
        }

        SaveConfig();
        NotifyChanged();
    }

    public void SetFavorite(string id, bool favorite)
    {
        var entry = Config.Items.FirstOrDefault(i => i.Id == id);
        if (entry is null)
        {
            return;
        }

        entry.Raw["fav"] = favorite;
        SaveConfig();
        NotifyChanged();
    }

    public bool IsFavorite(LibraryEntry entry) => Json.Bool(entry.Raw, "fav", false);

    // ---- Wallpaper -------------------------------------------------------
    public async Task ApplyWallpaperAsync(string id, int? monitor = null)
    {
        var target = monitor ?? (int.TryParse(Config.Monitor, out var parsed) ? parsed : -1);
        if (target >= 0)
        {
            Config.Assign[target] = id;
        }
        else
        {
            foreach (var info in MonitorService.All())
            {
                Config.Assign[info.Index] = id;
            }
        }

        SaveConfig();
        RestartWallpaper();
        await Task.CompletedTask;
        NotifyChanged();

        // Fehler nicht mit einer Erfolgsmeldung überschreiben.
        if (Wallpaper.LastError is null)
        {
            Say("Wallpaper angewendet.");
        }
    }

    public void RestartWallpaper()
    {
        _lastWallpaperStart = DateTime.UtcNow;
        var monitors = MonitorService.All();
        var assignments = new List<(int, Rect, string)>();
        foreach (var monitor in monitors)
        {
            if (Config.Assign.TryGetValue(monitor.Index, out var id))
            {
                var entry = Config.Items.FirstOrDefault(i => i.Id == id);
                if (entry is not null)
                {
                    assignments.Add((monitor.Index, monitor.Bounds, entry.Src));
                }
            }
        }

        if (assignments.Count == 0)
        {
            // Ohne Zuweisung bleibt der Bildschirm leer – das gehört ins Protokoll.
            LogMessage("Wallpaper",
                $"Nichts zu starten: {monitors.Count} Monitor(e), " +
                $"{Config.Assign.Count} Zuweisung(en), {Config.Items.Count} Einträge.");
            return;
        }

        Wallpaper.Start(assignments, Config.Volume, Config.Fit, Config.Volume == 0, null);
        if (Wallpaper.LastError is not null)
        {
            LogMessage("Wallpaper", Wallpaper.LastError);
            Say(Wallpaper.LastError);
        }
    }

    // ---- Tastenkürzel ----------------------------------------------------
    public void TogglePause()
    {
        if (!Wallpaper.IsRunning)
        {
            Say("Kein Wallpaper aktiv – zuerst eines anwenden.");
            return;
        }

        var paused = !Wallpaper.IsPaused;
        Wallpaper.SetPause(paused);
        Say(paused ? "Pausiert." : "Läuft weiter.");
    }

    public void NextWallpaper()
    {
        var items = Config.Items;
        if (items.Count == 0)
        {
            Say("Kein Wallpaper in der Bibliothek.");
            return;
        }

        var current = Config.Assign.Values.FirstOrDefault();
        var index = -1;
        for (var i = 0; i < items.Count; i++)
        {
            if (items[i].Id == current)
            {
                index = i;
                break;
            }
        }

        var next = items[(index + 1) % items.Count];
        PlayOnAllMonitors(next);
        Say($"Wallpaper: {next.Title}");
    }

    public void RandomWallpaper()
    {
        if (Config.Items.Count == 0)
        {
            Say("Kein Wallpaper in der Bibliothek.");
            return;
        }

        var current = Config.Assign.Values.FirstOrDefault();
        var pool = Config.Items.Where(item => item.Id != current).ToList();
        if (pool.Count == 0)
        {
            pool = Config.Items.ToList();
        }

        var pick = pool[Random.Shared.Next(pool.Count)];
        PlayOnAllMonitors(pick);
        Say($"Zufällig: {pick.Title}");
    }

    public void ToggleFavoriteCurrent()
    {
        var current = Config.Assign.Values.FirstOrDefault();
        var entry = Config.Items.FirstOrDefault(item => item.Id == current);
        if (entry is null)
        {
            Say("Kein Wallpaper aktiv.");
            return;
        }

        SetFavorite(entry.Id, !IsFavorite(entry));
        Say(IsFavorite(entry)
            ? $"„{entry.Title}“ ist jetzt Favorit."
            : $"„{entry.Title}“ ist kein Favorit mehr.");
    }

    private void PlayOnAllMonitors(LibraryEntry entry)
    {
        foreach (var monitor in MonitorService.All())
        {
            Config.Assign[monitor.Index] = entry.Id;
        }

        SaveConfig();
        RestartWallpaper();
        NotifyChanged();
    }

    // ---- Looks und Setup teilen -----------------------------------------
    public static readonly Dictionary<string, JsonObject> LookPresets = new(StringComparer.Ordinal)
    {
        ["Standard"] = new JsonObject { ["bar"] = new JsonObject { ["on"] = false, ["style"] = "Blase" }, ["appearance"] = "Glas" },
        ["Mitternacht"] = new JsonObject { ["bar"] = new JsonObject { ["on"] = true, ["style"] = "Leiste" }, ["appearance"] = "Glas", ["desk.theme"] = "Mitternacht" },
        ["Neon"] = new JsonObject { ["bar"] = new JsonObject { ["on"] = true, ["style"] = "Kreis" }, ["appearance"] = "Einfach", ["icon"] = "Neon" },
        ["Ruhig"] = new JsonObject { ["bar"] = new JsonObject { ["on"] = false }, ["appearance"] = "Einfach", ["desk.theme"] = "Ruhig" },
    };

    public void ApplyLook(string name)
    {
        if (!LookPresets.TryGetValue(name, out var preset))
        {
            return;
        }

        Config.Look = name;
        if (preset["appearance"] is JsonValue appearance && appearance.TryGetValue<string>(out var value))
        {
            Config.Appearance = value == "Einfach" ? "Einfach" : "Glas";
        }

        if (preset["icon"] is JsonValue icon && icon.TryGetValue<string>(out var iconValue))
        {
            Config.Icon = iconValue;
        }

        if (preset["bar"] is JsonObject bar)
        {
            foreach (var pair in bar)
            {
                Config.Bar[pair.Key] = pair.Value?.DeepClone();
            }
        }

        SaveConfig();
        NotifyChanged();
        Say($"Look „{name}“ angewendet.");
    }

    /// <summary>Exportiert nur Darstellung – keine Konten, Tokens oder Pfade.</summary>
    public string ExportSetup()
    {
        var bar = (JsonObject)Config.Bar.DeepClone();
        bar.Remove("x");
        bar.Remove("y");

        var payload = new JsonObject
        {
            ["wallura_setup"] = 1,
            ["version"] = Version,
            ["look"] = Config.Look,
            ["icon"] = Config.Icon,
            ["appearance"] = Config.Appearance,
            ["bar"] = bar,
            ["notch"] = Config.Notch.DeepClone(),
            ["widgets"] = Config.Widgets.DeepClone(),
            ["desk"] = Config.Desk.DeepClone(),
        };

        return payload.ToJsonString(new JsonSerializerOptions { WriteIndented = true });
    }

    public bool ImportSetup(string json)
    {
        try
        {
            if (JsonNode.Parse(json) is not JsonObject root || Json.Int(root, "wallura_setup", 0) != 1)
            {
                return false;
            }

            if (root["bar"] is JsonObject bar)
            {
                MergeSection(Config.Bar, bar, new[] { "on", "apps", "media", "status", "taskbar" }, new[] { "style", "side", "monitor" });
            }

            if (root["notch"] is JsonObject notch)
            {
                MergeSection(Config.Notch, notch, new[] { "on", "glass", "monitor" }, Array.Empty<string>());
            }

            if (root["widgets"] is JsonObject widgets)
            {
                MergeSection(Config.Widgets, widgets, new[] { "music", "battery", "ping", "clock_24h" }, new[] { "clock_style", "ping_host" });
            }

            if (root["desk"] is JsonObject desk)
            {
                MergeSection(Config.Desk, desk, new[] { "clock", "date" }, new[] { "pos", "color", "font", "text", "theme" });
            }

            Config.Look = WalluraConfig.Looks.Contains(Json.Str(root, "look", "")) ? Json.Str(root, "look", "Standard") : Config.Look;
            Config.Icon = WalluraConfig.Icons.Contains(Json.Str(root, "icon", "")) ? Json.Str(root, "icon", "Blau") : Config.Icon;
            Config.Appearance = Json.Str(root, "appearance", Config.Appearance) == "Einfach" ? "Einfach" : "Glas";

            SaveConfig();
            NotifyChanged();
            Say("Setup übernommen.");
            return true;
        }
        catch (Exception ex)
        {
            Log("Setup laden", ex);
            return false;
        }
    }

    private static void MergeSection(JsonObject target, JsonObject source, string[] boolKeys, string[] stringKeys)
    {
        foreach (var key in boolKeys)
        {
            if (source.ContainsKey(key))
            {
                target[key] = Json.Bool(source, key, Json.Bool(target, key, false));
            }
        }

        foreach (var key in stringKeys)
        {
            if (source[key] is JsonValue value && value.TryGetValue<string>(out var text) && text.Length > 0)
            {
                target[key] = text.Length > 120 ? text[..120] : text;
            }
        }
    }

    // ---- Updates ---------------------------------------------------------
    public async Task<UpdateInfo?> CheckUpdatesAsync(bool manual)
    {
        var repo = string.IsNullOrWhiteSpace(Config.UpdateRepo) ? UpdateClient.DefaultRepo : Config.UpdateRepo.Trim();
        if (!UpdateClient.IsValidRepo(repo))
        {
            Say("Update-Quelle ist nicht gültig eingestellt.");
            return null;
        }

        try
        {
            var info = await Updates.CheckAsync(repo, Version);
            if (info is null)
            {
                if (manual)
                {
                    Say($"Du hast die neueste Version (v{Version}).");
                }

                return null;
            }

            PendingUpdate = info;
            Say($"Neue Version v{info.Version} verfügbar.");
            NotifyChanged();
            return info;
        }
        catch (Exception ex)
        {
            Log("Update-Suche", ex);
            if (manual)
            {
                Say("Update-Suche fehlgeschlagen.");
            }

            return null;
        }
    }

    public async Task<string?> DownloadUpdateAsync(IProgress<double>? progress = null)
    {
        if (PendingUpdate is not { } info)
        {
            return null;
        }

        try
        {
            var path = await Updates.DownloadAsync(info, UpdateDirectory, progress);
            Say($"Update v{info.Version} heruntergeladen.");
            return path;
        }
        catch (Exception ex)
        {
            Log("Update-Download", ex);
            Say("Update-Download fehlgeschlagen.");
            return null;
        }
    }

    /// <summary>Startet den Installer still und beendet Wallura – wie in 2.x.</summary>
    public void InstallUpdate(string installerPath)
    {
        try
        {
            Process.Start(new ProcessStartInfo(installerPath, UpdateClient.InstallerArguments)
            {
                UseShellExecute = false,
                CreateNoWindow = true,
            });

            Task.Delay(800).ContinueWith(_ => Application.Current.Dispatcher.Invoke(() => Shutdown()));
        }
        catch (Exception ex)
        {
            Log("Update installieren", ex);
            Say("Update konnte nicht gestartet werden.");
        }
    }

    // ---- Autostart -------------------------------------------------------
    public static bool AutostartEnabled()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run");
            return key?.GetValue(AppName) is string value && value.Contains("Wallura", StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception)
        {
            return false;
        }
    }

    public static void SetAutostart(bool enabled)
    {
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run");
            if (enabled)
            {
                var exe = Environment.ProcessPath ?? Path.Combine(AppContext.BaseDirectory, "Wallura.exe");
                key.SetValue(AppName, $"\"{exe}\" --minimized");
            }
            else
            {
                key.DeleteValue(AppName, throwOnMissingValue: false);
            }
        }
        catch (Exception)
        {
        }
    }

    // ---- Konto-Sitzung ---------------------------------------------------
    public (string Name, string Token) LoadSession()
    {
        try
        {
            if (!File.Exists(SessionPath))
            {
                return ("", "");
            }

            var root = JsonNode.Parse(File.ReadAllText(SessionPath)) as JsonObject;
            var name = root is null ? "" : Json.Str(root, "name", "");
            var encrypted = root is null ? "" : Json.Str(root, "token", "");
            if (name.Length == 0 || encrypted.Length == 0)
            {
                return ("", "");
            }

            var bytes = ProtectedData.Unprotect(Convert.FromBase64String(encrypted),
                Encoding.UTF8.GetBytes("Wallura.Session.v3"), DataProtectionScope.CurrentUser);
            return (name, Encoding.UTF8.GetString(bytes));
        }
        catch (Exception)
        {
            // Nicht entschlüsselbar: saubere Neu-Anmeldung, kein Fehlerdialog.
            return ("", "");
        }
    }

    public void SaveSession(string name, string token)
    {
        try
        {
            var encrypted = Convert.ToBase64String(ProtectedData.Protect(
                Encoding.UTF8.GetBytes(token),
                Encoding.UTF8.GetBytes("Wallura.Session.v3"),
                DataProtectionScope.CurrentUser));

            var root = new JsonObject { ["name"] = name, ["token"] = encrypted };
            File.WriteAllText(SessionPath, root.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
        }
        catch (Exception ex)
        {
            Log("Sitzung speichern", ex);
        }
    }

    public void ClearSession()
    {
        try
        {
            if (File.Exists(SessionPath))
            {
                File.Delete(SessionPath);
            }
        }
        catch (Exception)
        {
        }
    }

    // ---- Admin -----------------------------------------------------------
    public async Task<bool> RefreshAdminStateAsync()
    {
        var valid = await Admin.CheckAsync();
        if (IsAdmin != valid)
        {
            IsAdmin = valid;
            NotifyChanged();
        }

        return valid;
    }

    public async Task<bool> AdminLoginAsync(string password)
    {
        try
        {
            await Admin.LoginAsync(NameRules.AdminName, password);
            IsAdmin = true;
            SaveConfig();
            NotifyChanged();
            Say("Als Administrator angemeldet.");
            return true;
        }
        catch (CloudException ex)
        {
            IsAdmin = false;
            Say(ex.Message);
            return false;
        }
        catch (Exception ex)
        {
            Log("Admin-Anmeldung", ex);
            IsAdmin = false;
            Say("Anmeldung nicht möglich.");
            return false;
        }
    }

    public async Task AdminLogoutAsync()
    {
        try
        {
            await Admin.LogoutAsync();
        }
        catch (Exception ex)
        {
            Log("Admin-Abmeldung", ex);
        }

        IsAdmin = false;
        SaveConfig();
        NotifyChanged();
        Say("Als Administrator abgemeldet.");
    }

    // ---- Handy-Dashboard -------------------------------------------------
    public PhoneDashboardServer? Phone => _phone;

    public async Task<PairingCode?> StartPhoneAsync()
    {
        try
        {
            _phone ??= new PhoneDashboardServer(
                new PhoneDashboardOptions
                {
                    Port = Config.PhonePort,
                    Enabled = true,
                    DeviceName = Environment.MachineName,
                },
                new PhoneStateBridge(this),
                new PhoneActionBridge(this));

            await _phone.StartAsync(_background.Token);
            Config.PhoneEnabled = true;
            Config.PhonePort = _phone.Port;
            SaveConfig();
            NotifyChanged();
            Say($"Handy-Dashboard läuft auf Port {_phone.Port}.");
            return _phone.CreatePairingCode();
        }
        catch (Exception ex)
        {
            Log("Handy-Dashboard", ex);
            Say("Handy-Dashboard konnte nicht gestartet werden.");
            return null;
        }
    }

    public async Task StopPhoneAsync()
    {
        if (_phone is not null)
        {
            await _phone.DisposeAsync();
            _phone = null;
        }

        Config.PhoneEnabled = false;
        SaveConfig();
        NotifyChanged();
    }

    // ---- Hintergrund -----------------------------------------------------
    public void StartBackground()
    {
        _ = Media.StartAsync();
        _ = Task.Run(() => BackgroundLoopAsync(_background.Token));

        if (Config.PhoneEnabled)
        {
            _ = StartPhoneAsync();
        }
    }

    private async Task BackgroundLoopAsync(CancellationToken token)
    {
        while (!token.IsCancellationRequested)
        {
            try
            {
                await Task.Delay(TimeSpan.FromSeconds(2), token);
                WatchFullscreen();
                RotateIfDue();
                RestartCrashedMpv();

                if (Admin.IsSignedIn)
                {
                    await RefreshAdminStateAsync();
                }
            }
            catch (OperationCanceledException)
            {
                return;
            }
            catch (Exception ex)
            {
                Log("Hintergrund", ex);
            }

            try
            {
                await Task.Delay(TimeSpan.FromSeconds(28), token);
            }
            catch (OperationCanceledException)
            {
                return;
            }
        }
    }

    private bool _fullscreen;

    private void WatchFullscreen()
    {
        if (!Config.PauseFullscreen)
        {
            return;
        }

        var foreground = Native.GetForegroundWindow();
        Native.GetWindowThreadProcessId(foreground, out var processId);
        if (foreground == IntPtr.Zero || processId == Environment.ProcessId)
        {
            _fullscreen = false;
            return;
        }

        Native.GetWindowRect(foreground, out var rect);
        var monitor = MonitorService.All().FirstOrDefault(m =>
            rect.Left <= m.Bounds.X + 1 && rect.Top <= m.Bounds.Y + 1
            && rect.Right >= m.Bounds.Right - 1 && rect.Bottom >= m.Bounds.Bottom - 1);

        var fullscreen = monitor is not null;
        if (fullscreen != _fullscreen)
        {
            _fullscreen = fullscreen;
            Wallpaper.SetPause(fullscreen);
        }
    }

    private void RotateIfDue()
    {
        if (Config.RotateMin <= 0 || Config.Items.Count < 2)
        {
            return;
        }

        if (DateTime.UtcNow - _lastRotate < TimeSpan.FromMinutes(Config.RotateMin))
        {
            return;
        }

        _lastRotate = DateTime.UtcNow;

        if (Config.QuietHours && DateTime.Now.Hour is >= 22 or < 7)
        {
            return;
        }

        if (Config.PauseBattery && Status.Battery() is { HasBattery: true, Charging: false })
        {
            return;
        }

        var pool = Config.FavPlaylist ? Config.Items.Where(IsFavorite).ToList() : Config.Items.ToList();
        if (pool.Count == 0)
        {
            pool = Config.Items.ToList();
        }

        var pick = pool[Random.Shared.Next(pool.Count)];
        foreach (var monitor in MonitorService.All())
        {
            Config.Assign[monitor.Index] = pick.Id;
        }

        SaveConfig();
        RestartWallpaper();
        NotifyChanged();
        if (Config.NotifyRotate)
        {
            Say($"Wallpaper gewechselt: {pick.Title}");
        }
    }

    private void RestartCrashedMpv()
    {
        if (Config.Items.Count == 0 || !Config.Assign.Any())
        {
            return;
        }

        // Nach einem Fehlstart nicht im Sekundentakt neue mpv-Prozesse starten.
        if (DateTime.UtcNow - _lastWallpaperStart < TimeSpan.FromSeconds(30))
        {
            return;
        }

        if (!Wallpaper.IsRunning || Wallpaper.AnyCrashed())
        {
            RestartWallpaper();
        }
    }

    // ---- Beenden ---------------------------------------------------------
    public void Shutdown()
    {
        SaveConfig();
        _taskbar.Restore();
        Wallpaper.Stop();
        Clipboard.Dispose();
        _background.Cancel();
        try
        {
            _phone?.DisposeAsync().AsTask().Wait(1500);
        }
        catch (Exception)
        {
        }
    }

    public void Dispose()
    {
        Shutdown();
        Media.Dispose();
        Status.Dispose();
        _http.Dispose();
        Admin.Dispose();
        _background.Dispose();
    }

    /// <summary>DPAPI (<c>CurrentUser</c>): das Admin-Token liegt nie im Klartext in der Config.</summary>
    private sealed class ConfigSecretStore : ISecretStore
    {
        private static readonly byte[] Entropy = Encoding.UTF8.GetBytes("Wallura.Admin.Token.v3");
        private readonly AppServices _services;

        public ConfigSecretStore(AppServices services) => _services = services;

        public string Load()
        {
            var value = _services.Config.AdminTokenProtected;
            if (string.IsNullOrWhiteSpace(value))
            {
                return "";
            }

            try
            {
                var bytes = ProtectedData.Unprotect(Convert.FromBase64String(value), Entropy, DataProtectionScope.CurrentUser);
                return Encoding.UTF8.GetString(bytes);
            }
            catch (Exception)
            {
                // Nicht entschlüsselbar (anderer Benutzer/PC): sauber neu anmelden.
                return "";
            }
        }

        public void Save(string token)
        {
            var bytes = ProtectedData.Protect(Encoding.UTF8.GetBytes(token), Entropy, DataProtectionScope.CurrentUser);
            _services.Config.AdminTokenProtected = Convert.ToBase64String(bytes);
            _services.SaveConfig();
        }

        public void Clear()
        {
            _services.Config.AdminTokenProtected = "";
            _services.SaveConfig();
        }
    }
}
