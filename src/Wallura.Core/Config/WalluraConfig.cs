using System.Text.Json;
using System.Text.Json.Nodes;

namespace Wallura.Core.Config;

/// <summary>Kleine, tolerante Lesehelfer: ein kaputter Wert darf nie den Start verhindern.</summary>
public static class Json
{
    public static bool Bool(JsonObject obj, string key, bool fallback)
    {
        var node = obj[key];
        if (node is not JsonValue value)
        {
            return fallback;
        }

        if (value.TryGetValue<bool>(out var b))
        {
            return b;
        }

        if (value.TryGetValue<int>(out var i))
        {
            return i != 0;
        }

        if (value.TryGetValue<string>(out var s))
        {
            return s.Trim().ToLowerInvariant() is "1" or "true" or "yes" or "on" or "ja";
        }

        return fallback;
    }

    public static string Str(JsonObject obj, string key, string fallback)
        => obj[key] is JsonValue value && value.TryGetValue<string>(out var s) && !string.IsNullOrWhiteSpace(s) ? s : fallback;

    public static int Int(JsonObject obj, string key, int fallback)
    {
        var node = obj[key];
        if (node is not JsonValue value)
        {
            return fallback;
        }

        if (value.TryGetValue<int>(out var i))
        {
            return i;
        }

        if (value.TryGetValue<double>(out var d))
        {
            return (int)Math.Round(d);
        }

        return value.TryGetValue<string>(out var s) && int.TryParse(s, out var parsed) ? parsed : fallback;
    }

    public static double Double(JsonObject obj, string key, double fallback)
    {
        var node = obj[key];
        if (node is not JsonValue value)
        {
            return fallback;
        }

        if (value.TryGetValue<double>(out var d))
        {
            return d;
        }

        if (value.TryGetValue<int>(out var i))
        {
            return i;
        }

        return value.TryGetValue<string>(out var s)
               && double.TryParse(s, System.Globalization.NumberStyles.Float,
                   System.Globalization.CultureInfo.InvariantCulture, out var parsed)
            ? parsed
            : fallback;
    }

    public static JsonObject Section(JsonObject root, string name)
    {
        if (root[name] is JsonObject existing)
        {
            return existing;
        }

        var created = new JsonObject();
        root[name] = created;
        return created;
    }

    public static void Set(JsonObject obj, string key, JsonNode? value) => obj[key] = value;
}

public sealed record LibraryEntry(string Id, string Src, string Kind, string Title, JsonObject Raw);

/// <summary>
/// Wallura-Einstellungen. Die geladene JSON-Datei bleibt vollständig erhalten:
/// unbekannte Schlüssel (auch aus künftigen Versionen) werden beim Speichern
/// unverändert zurückgeschrieben.
/// </summary>
public sealed class WalluraConfig
{
    public const int CurrentSchema = 3;

    public static readonly string[] FitValues = { "cover", "contain", "stretch" };
    public static readonly string[] Qualities = { "720", "1080", "1440", "2160" };
    public static readonly string[] SortValues = { "new", "az", "plays", "fav" };
    public static readonly string[] Appearances = { "Glas", "Einfach" };
    public static readonly string[] Icons = { "Blau", "Neon", "Violett", "Gold", "Mint", "Anthrazit" };
    public static readonly string[] Looks = { "Standard", "Mitternacht", "Neon", "Ruhig" };
    public static readonly string[] BarStyles = { "Blase", "Leiste", "Kreis" };
    public static readonly string[] BarSides = { "Aus", "Links", "Rechts" };
    public static readonly string[] DayClockStyles = { "Gestapelt", "Nebeneinander", "Minimal", "Kontur" };
    public static readonly int[] RotateMinutes = { 0, 5, 15, 30, 60, 180 };

    private readonly JsonObject _root;

    private WalluraConfig(JsonObject root) => _root = root;

    public JsonObject Root => _root;

    // ---- Bibliothek ------------------------------------------------------
    public List<LibraryEntry> Items { get; private set; } = new();
    public Dictionary<int, string> Assign { get; private set; } = new();
    public string NightId { get; set; } = "";
    public string LastKind { get; set; } = "Alle";
    public string Sort { get; set; } = "new";

    // ---- Wiedergabe ------------------------------------------------------
    public int Volume { get; set; }
    public string Fit { get; set; } = "cover";
    public string Quality { get; set; } = "1080";
    public int FpsLimit { get; set; } = 30;
    public double Speed { get; set; } = 1.0;
    public int Brightness { get; set; } = 100;
    public bool Flip { get; set; }
    public bool Rotate180 { get; set; }
    public bool Grayscale { get; set; }
    public string Monitor { get; set; } = "all";

    // ---- Automatik -------------------------------------------------------
    public int RotateMin { get; set; }
    public bool FavPlaylist { get; set; }
    public bool QuietHours { get; set; }
    public bool PauseBattery { get; set; }
    public bool RandomStart { get; set; }
    public bool NotifyRotate { get; set; } = true;
    public bool PauseFullscreen { get; set; } = true;

    // ---- App -------------------------------------------------------------
    public bool Autostart { get; set; }
    public bool AutoUpdate { get; set; } = true;
    public string UpdateRepo { get; set; } = "";
    public string Appearance { get; set; } = "Glas";
    public string Icon { get; set; } = "Blau";
    public string Look { get; set; } = "Standard";

    /// <summary>DPAPI-geschütztes Admin-Token (Base64). Nie Klartext.</summary>
    public string AdminTokenProtected { get; set; } = "";

    /// <summary>Zwischenablage-Verlauf: nur lokal, standardmäßig aus (Opt-in).</summary>
    public bool ClipboardHistoryEnabled { get; set; }

    /// <summary>Handy-Dashboard: standardmäßig aus.</summary>
    public bool PhoneEnabled { get; set; }
    public int PhonePort { get; set; } = 7345;

    public JsonObject Bar { get; private set; } = new();
    public JsonObject Notch { get; private set; } = new();
    public JsonObject Widgets { get; private set; } = new();
    public JsonObject Desk { get; private set; } = new();

    public static WalluraConfig CreateDefault() => new(DefaultRoot());

    public static WalluraConfig Load(string path)
    {
        JsonObject root;
        try
        {
            root = File.Exists(path) && JsonNode.Parse(File.ReadAllText(path)) is JsonObject obj
                ? obj
                : new JsonObject();
        }
        catch (Exception)
        {
            // Beschädigte Datei: mit Vorgaben starten, die alte Datei bleibt liegen.
            root = new JsonObject();
        }

        var config = new WalluraConfig(root);
        config.Read();
        config.Migrate();
        return config;
    }

    public static WalluraConfig FromJson(string json)
    {
        var root = JsonNode.Parse(json) as JsonObject ?? new JsonObject();
        var config = new WalluraConfig(root);
        config.Read();
        config.Migrate();
        return config;
    }

    private static JsonObject DefaultRoot() => new()
    {
        ["items"] = new JsonArray(),
        ["assign"] = new JsonObject(),
        ["volume"] = 0,
        ["fit"] = "cover",
        ["monitor"] = "all",
        ["quality"] = "1080",
        ["fps_limit"] = 30,
        ["rotate_min"] = 0,
        ["sort"] = "new",
        ["fav_playlist"] = false,
        ["quiet_hours"] = false,
        ["pause_battery"] = false,
        ["random_start"] = false,
        ["notify_rotate"] = true,
        ["speed"] = 1.0,
        ["flip"] = false,
        ["rotate180"] = false,
        ["brightness"] = 100,
        ["grayscale"] = false,
        ["night_id"] = "",
        ["last_kind"] = "Alle",
        ["pause_fullscreen"] = true,
        ["autostart"] = false,
        ["auto_update"] = true,
        ["update_repo"] = "",
        ["admin_token"] = "",
        ["appearance"] = "Glas",
        ["icon"] = "Blau",
        ["bar"] = new JsonObject
        {
            ["on"] = false,
            ["style"] = "Blase",
            ["side"] = "Aus",
            ["apps"] = true,
            ["media"] = true,
            ["status"] = true,
            ["taskbar"] = true,
            ["monitor"] = 0,
            ["x"] = null,
            ["y"] = null,
        },
        ["notch"] = new JsonObject { ["on"] = false, ["monitor"] = 0, ["glass"] = true },
        ["widgets"] = new JsonObject
        {
            ["music"] = false,
            ["battery"] = false,
            ["ping"] = false,
            ["clock_style"] = "Gestapelt",
            ["monitors"] = new JsonArray(),
            ["ping_host"] = "1.1.1.1:443",
            ["clock_24h"] = true,
        },
        ["look"] = "Standard",
        ["desk"] = new JsonObject
        {
            ["bg"] = "",
            ["theme"] = "Anime-Dämmerung",
            ["clock"] = true,
            ["date"] = true,
            ["text"] = "",
            ["pos"] = "Unten links",
            ["color"] = "Weiß",
            ["font"] = "Segoe UI",
            ["size"] = 72,
        },
        ["schema"] = CurrentSchema,
    };

    private void Read()
    {
        Volume = Math.Clamp(Json.Int(_root, "volume", 0), 0, 100);
        Fit = Pick(Json.Str(_root, "fit", "cover"), FitValues, "cover");
        Quality = Pick(Json.Str(_root, "quality", "1080"), Qualities, "1080");
        Monitor = Json.Str(_root, "monitor", "all");
        FpsLimit = Json.Int(_root, "fps_limit", 30);
        Speed = Json.Double(_root, "speed", 1.0);
        Brightness = Math.Clamp(Json.Int(_root, "brightness", 100), 0, 100);
        Flip = Json.Bool(_root, "flip", false);
        Rotate180 = Json.Bool(_root, "rotate180", false);
        Grayscale = Json.Bool(_root, "grayscale", false);

        RotateMin = PickInt(Json.Int(_root, "rotate_min", 0), RotateMinutes, 0);
        FavPlaylist = Json.Bool(_root, "fav_playlist", false);
        QuietHours = Json.Bool(_root, "quiet_hours", false);
        PauseBattery = Json.Bool(_root, "pause_battery", false);
        RandomStart = Json.Bool(_root, "random_start", false);
        NotifyRotate = Json.Bool(_root, "notify_rotate", true);
        PauseFullscreen = Json.Bool(_root, "pause_fullscreen", true);
        Sort = Pick(Json.Str(_root, "sort", "new"), SortValues, "new");
        LastKind = Json.Str(_root, "last_kind", "Alle");
        NightId = Json.Str(_root, "night_id", "");

        Autostart = Json.Bool(_root, "autostart", false);
        AutoUpdate = Json.Bool(_root, "auto_update", true);
        UpdateRepo = Json.Str(_root, "update_repo", "");
        Appearance = Json.Str(_root, "appearance", "Glas");
        if (Appearance != "Einfach")
        {
            Appearance = "Glas";
        }

        Icon = Pick(Json.Str(_root, "icon", "Blau"), Icons, "Blau");
        Look = Pick(Json.Str(_root, "look", "Standard"), Looks, "Standard");
        AdminTokenProtected = Json.Str(_root, "admin_token", "");
        ClipboardHistoryEnabled = Json.Bool(_root, "clipboard_history", false);
        PhoneEnabled = Json.Bool(_root, "phone_on", false);
        PhonePort = Json.Int(_root, "phone_port", 7345);

        Bar = Json.Section(_root, "bar");
        Notch = Json.Section(_root, "notch");
        Widgets = Json.Section(_root, "widgets");
        Desk = Json.Section(_root, "desk");

        // Bibliothek: nur Einträge mit id und src, so wie die Python-Fassung.
        Items = new List<LibraryEntry>();
        if (_root["items"] is JsonArray array)
        {
            foreach (var node in array)
            {
                if (node is not JsonObject item)
                {
                    continue;
                }

                var id = Json.Str(item, "id", "");
                var src = Json.Str(item, "src", "");
                if (id.Length == 0 || src.Length == 0)
                {
                    continue;
                }

                var kind = Json.Str(item, "kind", DetectKind(src));
                if (kind is not ("local" or "youtube" or "web"))
                {
                    kind = DetectKind(src);
                }

                Items.Add(new LibraryEntry(id, src, kind, Json.Str(item, "title", src), item));
            }
        }

        Assign = new Dictionary<int, string>();
        if (_root["assign"] is JsonObject assign)
        {
            foreach (var pair in assign)
            {
                if (int.TryParse(pair.Key, out var monitor) && pair.Value is JsonValue value
                    && value.TryGetValue<string>(out var wallpaperId) && !string.IsNullOrWhiteSpace(wallpaperId))
                {
                    Assign[monitor] = wallpaperId;
                }
            }
        }
    }

    /// <summary>Migrationen, die auch die Python-Fassung kennt.</summary>
    public void Migrate()
    {
        // Vor 1.1: ein Wallpaper für alle Monitore.
        if (_root["current"] is JsonValue legacy && legacy.TryGetValue<string>(out var legacyId)
            && !string.IsNullOrWhiteSpace(legacyId) && Assign.Count == 0)
        {
            Assign[0] = legacyId;
        }

        _root["current"] = null;

        // Alter Besitzer-Token der Übersicht: wird nicht mehr verwendet.
        _root.Remove("cloud_token");

        var schema = Json.Int(_root, "schema", 0);
        if (schema != CurrentSchema)
        {
            _root["schema"] = CurrentSchema;
        }

        // Alt-Einträge ohne Titel reparieren.
        foreach (var entry in Items)
        {
            entry.Raw["title"] = entry.Title;
            entry.Raw["kind"] = entry.Kind;
        }
    }

    public void Save(string path)
    {
        WriteTyped();
        var directory = Path.GetDirectoryName(path);
        if (!string.IsNullOrEmpty(directory))
        {
            Directory.CreateDirectory(directory);
        }

        var temporary = path + ".tmp";
        File.WriteAllText(temporary, _root.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
        File.Move(temporary, path, overwrite: true);
    }

    private void WriteTyped()
    {
        _root["volume"] = Volume;
        _root["fit"] = Fit;
        _root["quality"] = Quality;
        _root["monitor"] = Monitor;
        _root["fps_limit"] = FpsLimit;
        _root["speed"] = Speed;
        _root["brightness"] = Brightness;
        _root["flip"] = Flip;
        _root["rotate180"] = Rotate180;
        _root["grayscale"] = Grayscale;
        _root["rotate_min"] = RotateMin;
        _root["fav_playlist"] = FavPlaylist;
        _root["quiet_hours"] = QuietHours;
        _root["pause_battery"] = PauseBattery;
        _root["random_start"] = RandomStart;
        _root["notify_rotate"] = NotifyRotate;
        _root["pause_fullscreen"] = PauseFullscreen;
        _root["sort"] = Sort;
        _root["last_kind"] = LastKind;
        _root["night_id"] = NightId;
        _root["autostart"] = Autostart;
        _root["auto_update"] = AutoUpdate;
        _root["update_repo"] = UpdateRepo;
        _root["appearance"] = Appearance;
        _root["icon"] = Icon;
        _root["look"] = Look;
        _root["admin_token"] = AdminTokenProtected;
        _root["clipboard_history"] = ClipboardHistoryEnabled;
        _root["phone_on"] = PhoneEnabled;
        _root["phone_port"] = PhonePort;
        _root["schema"] = CurrentSchema;

        var items = new JsonArray();
        foreach (var entry in Items)
        {
            items.Add(entry.Raw.DeepClone());
        }

        _root["items"] = items;

        var assign = new JsonObject();
        foreach (var pair in Assign)
        {
            assign[pair.Key.ToString(System.Globalization.CultureInfo.InvariantCulture)] = pair.Value;
        }

        _root["assign"] = assign;
    }

    public static string DetectKind(string src)
    {
        if (src.Contains("youtube.com", StringComparison.OrdinalIgnoreCase)
            || src.Contains("youtu.be", StringComparison.OrdinalIgnoreCase))
        {
            return "youtube";
        }

        return src.StartsWith("http", StringComparison.OrdinalIgnoreCase) ? "web" : "local";
    }

    private static string Pick(string value, string[] allowed, string fallback)
        => allowed.Contains(value, StringComparer.Ordinal) ? value : fallback;

    private static int PickInt(int value, int[] allowed, int fallback) => allowed.Contains(value) ? value : fallback;

    /// <summary>Setzt einen Wert in einem Abschnitt (z. B. <c>bar.on</c>) und speichert nichts.</summary>
    public void SetSectionValue(string section, string key, JsonNode? value)
    {
        var target = section switch
        {
            "bar" => Bar,
            "notch" => Notch,
            "widgets" => Widgets,
            "desk" => Desk,
            _ => throw new ArgumentOutOfRangeException(nameof(section)),
        };
        target[key] = value;
    }
}
