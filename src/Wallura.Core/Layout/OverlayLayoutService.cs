namespace Wallura.Core.Layout;

/// <summary>Anker, an dem ein Overlay-Element sitzt.</summary>
public enum OverlayAnchor
{
    TopLeft,
    TopCenter,
    TopRight,
    RightCenter,
    BottomRight,
    BottomCenter,
    BottomLeft,
    LeftCenter,
}

/// <summary>Art des Elements – bestimmt die Reihenfolge der Platzvergabe.</summary>
public enum OverlayKind
{
    Notch = 0,
    Taskbar = 1,
    Panel = 2,
    Widget = 3,
    DesktopOverlay = 4,
}

/// <summary>Ein zu platzierendes Element. Größen sind bereits DPI-skaliert (physische Pixel).</summary>
public sealed record OverlayRequest(
    string Id,
    OverlayKind Kind,
    OverlayAnchor Anchor,
    Size Size,
    int Priority = 0);

/// <summary>Ein Monitor mit Arbeitsbereich (<c>rcWork</c>) und Skalierung.</summary>
public sealed record MonitorInfo(
    int Index,
    Rect Bounds,
    Rect WorkArea,
    double DpiScale = 1.0,
    bool IsPrimary = true);

/// <summary>Ergebnis für ein Element. <see cref="Placed"/> ist falsch, wenn kein freier Platz blieb.</summary>
public sealed record Placement(string Id, Rect Bounds)
{
    public bool Placed => Bounds.Width > 0 && Bounds.Height > 0;
}

public sealed class LayoutResult
{
    private readonly Dictionary<string, Placement> _byId;

    public LayoutResult(IReadOnlyList<Placement> items, IReadOnlyList<string> unplaced)
    {
        Items = items;
        Unplaced = unplaced;
        _byId = items.ToDictionary(p => p.Id, StringComparer.Ordinal);
    }

    public IReadOnlyList<Placement> Items { get; }
    public IReadOnlyList<string> Unplaced { get; }
    public bool AllPlaced => Unplaced.Count == 0;

    public Placement? Find(string id) => _byId.TryGetValue(id, out var p) ? p : null;

    public Rect this[string id] => _byId.TryGetValue(id, out var p) ? p.Bounds : default;
}

/// <summary>
/// Berechnet die Positionen aller Overlay-Elemente eines Monitors so, dass sich keine
/// zwei Rechtecke schneiden und alles im Arbeitsbereich liegt.
///
/// Verfahren: Jedes Element wird zuerst an seinem Anker versucht. Passt es dort nicht,
/// werden Kandidatenpositionen aus den Ankerkanten und den Kanten der bereits
/// platzierten Elemente gebildet (mit Mindestabstand) und die nächstgelegene freie
/// Position gewählt. Überlappungsfreiheit und Arbeitsbereich werden für jeden
/// Kandidaten ausdrücklich geprüft – sie sind damit garantiert, nicht nur wahrscheinlich.
/// </summary>
public sealed class OverlayLayoutService
{
    /// <summary>Mindestabstand in DIP (wird mit der Monitorskalierung multipliziert).</summary>
    public const double GapDips = 16.0;

    /// <summary>Toleranz gegen Rundungsreste bei 125 % / 150 % Skalierung.</summary>
    private const double Epsilon = 0.01;

    public double GapFor(MonitorInfo monitor) => GapDips * Math.Clamp(monitor.DpiScale, 0.5, 4.0);

    public LayoutResult Resolve(MonitorInfo monitor, IEnumerable<OverlayRequest> requests)
    {
        ArgumentNullException.ThrowIfNull(monitor);
        ArgumentNullException.ThrowIfNull(requests);

        var gap = GapFor(monitor);
        var work = monitor.WorkArea;
        var placed = new List<Placement>();
        var unplaced = new List<string>();

        // Feste Reihenfolge: Notch vor Leiste vor Panel vor Widgets. Innerhalb einer
        // Gruppe entscheidet Priority, dann die Id (stabile, testbare Ergebnisse).
        var ordered = requests
            .Where(r => r.Size.Width > 0 && r.Size.Height > 0)
            .OrderBy(r => r.Kind)
            .ThenByDescending(r => r.Priority)
            .ThenBy(r => r.Id, StringComparer.Ordinal)
            .ToList();

        foreach (var request in ordered)
        {
            var preferred = PreferredTopLeft(work, request.Size, request.Anchor, gap);
            var spot = FindSpot(work, placed, request.Size, preferred, gap, enforceGap: true)
                       ?? FindSpot(work, placed, request.Size, preferred, gap, enforceGap: false);

            if (spot is { } rect)
            {
                placed.Add(new Placement(request.Id, rect));
            }
            else
            {
                unplaced.Add(request.Id);
            }
        }

        return new LayoutResult(placed, unplaced);
    }

    /// <summary>Position, die der Anker ohne Rücksicht auf andere Elemente ergäbe.</summary>
    public static Rect PreferredTopLeft(Rect work, Size size, OverlayAnchor anchor, double gap)
    {
        double x, y;
        switch (anchor)
        {
            case OverlayAnchor.TopLeft:
                x = work.X + gap; y = work.Y + gap; break;
            case OverlayAnchor.TopCenter:
                x = work.X + (work.Width - size.Width) / 2; y = work.Y + gap; break;
            case OverlayAnchor.TopRight:
                x = work.Right - size.Width - gap; y = work.Y + gap; break;
            case OverlayAnchor.RightCenter:
                x = work.Right - size.Width - gap; y = work.Y + (work.Height - size.Height) / 2; break;
            case OverlayAnchor.BottomRight:
                x = work.Right - size.Width - gap; y = work.Bottom - size.Height - gap; break;
            case OverlayAnchor.BottomCenter:
                x = work.X + (work.Width - size.Width) / 2; y = work.Bottom - size.Height - gap; break;
            case OverlayAnchor.BottomLeft:
                x = work.X + gap; y = work.Bottom - size.Height - gap; break;
            case OverlayAnchor.LeftCenter:
                x = work.X + gap; y = work.Y + (work.Height - size.Height) / 2; break;
            default:
                x = work.X + gap; y = work.Y + gap; break;
        }

        return new Rect(x, y, size.Width, size.Height);
    }

    private static Rect? FindSpot(
        Rect work,
        List<Placement> placed,
        Size size,
        Rect preferred,
        double gap,
        bool enforceGap)
    {
        if (size.Width > work.Width + Epsilon || size.Height > work.Height + Epsilon)
        {
            return null;
        }

        var xs = new SortedSet<double>();
        var ys = new SortedSet<double>();

        static double Round(double v) => Math.Round(v, 3);

        void AddX(double value) => xs.Add(Round(Math.Clamp(value, work.X, Math.Max(work.X, work.Right - size.Width))));
        void AddY(double value) => ys.Add(Round(Math.Clamp(value, work.Y, Math.Max(work.Y, work.Bottom - size.Height))));

        // Ankerkanten und Wunschposition.
        AddX(preferred.X);
        AddY(preferred.Y);
        AddX(work.X + gap);
        AddY(work.Y + gap);
        AddX(work.Right - size.Width - gap);
        AddY(work.Bottom - size.Height - gap);
        AddX(work.X + (work.Width - size.Width) / 2);
        AddY(work.Y + (work.Height - size.Height) / 2);

        // Kanten der bereits platzierten Elemente – damit lassen sich die Elemente
        // lückenlos aneinanderreihen.
        foreach (var other in placed)
        {
            var b = other.Bounds;
            AddX(b.Right + gap);
            AddX(b.X - size.Width - gap);
            AddX(b.X);
            AddY(b.Bottom + gap);
            AddY(b.Y - size.Height - gap);
            AddY(b.Y);
        }

        Rect? best = null;
        var bestDistance = double.MaxValue;

        foreach (var y in ys)
        {
            foreach (var x in xs)
            {
                var candidate = new Rect(x, y, size.Width, size.Height);
                if (!work.Contains(candidate, 0.5))
                {
                    continue;
                }

                var blocked = false;
                foreach (var other in placed)
                {
                    var obstacle = enforceGap ? other.Bounds.Inflate(gap, gap) : other.Bounds;
                    if (obstacle.IntersectsWith(candidate))
                    {
                        blocked = true;
                        break;
                    }
                }

                if (blocked)
                {
                    continue;
                }

                var dx = x - preferred.X;
                var dy = y - preferred.Y;
                var distance = dx * dx + dy * dy;
                if (distance < bestDistance - 1e-9)
                {
                    bestDistance = distance;
                    best = candidate;
                }
            }
        }

        return best;
    }
}

/// <summary>Ein-/Ausschalten der Elemente je Monitor (Einstellungen).</summary>
public sealed class MonitorOverlaySettings
{
    public bool Notch { get; set; }
    public bool Taskbar { get; set; } = true;
    public bool TaskbarVertical { get; set; }
    public bool TaskbarRight { get; set; }
    public bool Panel { get; set; } = true;
    public bool MusicWidget { get; set; }
    public bool BatteryWidget { get; set; }
    public bool PingWidget { get; set; }
    public bool ClockWidget { get; set; }
    public bool DesktopClock { get; set; } = true;

    public MonitorOverlaySettings Clone() => (MonitorOverlaySettings)MemberwiseClone();
}

/// <summary>Erzeugt aus den Einstellungen die Layout-Anfragen (Größen in DIP).</summary>
public static class OverlayRequestFactory
{
    public static readonly Size NotchSize = new(380, 40);
    public static readonly Size TaskbarSize = new(560, 52);
    public static readonly Size TaskbarVerticalSize = new(64, 420);
    public static readonly Size PanelSize = new(720, 480);
    public static readonly Size WidgetSize = new(220, 150);
    public static readonly Size DesktopClockSize = new(260, 140);

    public static List<OverlayRequest> Build(MonitorOverlaySettings settings, double dpiScale)
    {
        ArgumentNullException.ThrowIfNull(settings);
        var scale = Math.Clamp(dpiScale, 0.5, 4.0);
        Size Scaled(Size s) => new(s.Width * scale, s.Height * scale);

        var list = new List<OverlayRequest>();

        if (settings.Notch)
        {
            list.Add(new OverlayRequest("notch", OverlayKind.Notch, OverlayAnchor.TopCenter, Scaled(NotchSize)));
        }

        if (settings.Taskbar)
        {
            if (settings.TaskbarVertical)
            {
                list.Add(new OverlayRequest("taskbar", OverlayKind.Taskbar,
                    settings.TaskbarRight ? OverlayAnchor.RightCenter : OverlayAnchor.LeftCenter,
                    Scaled(TaskbarVerticalSize)));
            }
            else
            {
                list.Add(new OverlayRequest("taskbar", OverlayKind.Taskbar, OverlayAnchor.BottomCenter,
                    Scaled(TaskbarSize)));
            }
        }

        if (settings.Panel)
        {
            list.Add(new OverlayRequest("panel", OverlayKind.Panel, OverlayAnchor.TopCenter, Scaled(PanelSize)));
        }

        if (settings.MusicWidget)
        {
            list.Add(new OverlayRequest("widget-music", OverlayKind.Widget, OverlayAnchor.BottomLeft,
                Scaled(WidgetSize), 3));
        }

        if (settings.BatteryWidget)
        {
            list.Add(new OverlayRequest("widget-battery", OverlayKind.Widget, OverlayAnchor.BottomRight,
                Scaled(WidgetSize), 2));
        }

        if (settings.PingWidget)
        {
            list.Add(new OverlayRequest("widget-ping", OverlayKind.Widget, OverlayAnchor.TopLeft,
                Scaled(WidgetSize), 1));
        }

        if (settings.ClockWidget)
        {
            list.Add(new OverlayRequest("widget-clock", OverlayKind.Widget, OverlayAnchor.TopRight,
                Scaled(WidgetSize), 0));
        }

        if (settings.DesktopClock)
        {
            list.Add(new OverlayRequest("desktop-clock", OverlayKind.DesktopOverlay, OverlayAnchor.BottomLeft,
                Scaled(DesktopClockSize)));
        }

        return list;
    }
}
