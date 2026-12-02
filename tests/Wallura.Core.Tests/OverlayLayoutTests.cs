using Wallura.Core.Layout;
using Xunit;

namespace Wallura.Core.Tests;

/// <summary>
/// Der vom Auftrag verlangte Test: alle Overlay-Elemente an, fünf Auflösungen,
/// kein Rechteck darf ein anderes schneiden, alles muss im Arbeitsbereich liegen.
/// </summary>
public class OverlayLayoutTests
{
    private static readonly OverlayLayoutService Service = new();

    public static TheoryData<int, int, int, int, double> Displays => new()
    {
        { 1280, 720, 0, 0, 1.0 },
        { 1920, 1080, 0, 0, 1.0 },
        { 2560, 1440, 0, 0, 1.0 },
        { 3840, 2160, 0, 0, 1.0 },
        { 1080, 1920, 0, 0, 1.0 },
    };

    private static MonitorOverlaySettings AllOn() => new()
    {
        Notch = true,
        Taskbar = true,
        Panel = true,
        MusicWidget = true,
        BatteryWidget = true,
        PingWidget = true,
        ClockWidget = true,
        DesktopClock = true,
    };

    [Theory]
    [MemberData(nameof(Displays))]
    public void AlleElemente_Ueberschneiden_Sich_Nicht(int width, int height, int x, int y, double scale)
    {
        var monitor = new MonitorInfo(0, new Rect(x, y, width, height), new Rect(x, y, width, height), scale);
        var requests = OverlayRequestFactory.Build(AllOn(), scale);

        var result = Service.Resolve(monitor, requests);

        Assert.True(result.AllPlaced, $"Nicht platziert: {string.Join(", ", result.Unplaced)}");
        Assert.Equal(requests.Count, result.Items.Count);
        AssertNoOverlaps(result);
        AssertInside(result, monitor.WorkArea);
    }

    [Theory]
    [InlineData(1.25)]
    [InlineData(1.5)]
    [InlineData(1.75)]
    [InlineData(2.0)]
    public void Skalierung_Vergroessert_Abstaende_Ohne_Ueberschneidung(double scale)
    {
        var work = new Rect(0, 0, 2560, 1440);
        var monitor = new MonitorInfo(0, work, work, scale);
        var result = Service.Resolve(monitor, OverlayRequestFactory.Build(AllOn(), scale));

        Assert.True(result.AllPlaced, $"Nicht platziert bei {scale:P0}: {string.Join(", ", result.Unplaced)}");
        AssertNoOverlaps(result);
        AssertInside(result, work);
    }

    [Fact]
    public void Anker_Werden_Eingehalten_Wenn_Frei()
    {
        var work = new Rect(0, 0, 3840, 2160);
        var monitor = new MonitorInfo(0, work, work, 1.0);
        var result = Service.Resolve(monitor, new[]
        {
            new OverlayRequest("notch", OverlayKind.Notch, OverlayAnchor.TopCenter, new Size(380, 40)),
        });

        var notch = result["notch"];
        Assert.Equal(16, notch.Y, 3);
        Assert.Equal((3840 - 380) / 2.0, notch.X, 3);
    }

    [Fact]
    public void Leiste_Weicht_Der_Notch_Aus()
    {
        var work = new Rect(0, 0, 1280, 720);
        var monitor = new MonitorInfo(0, work, work, 1.0);
        var result = Service.Resolve(monitor, OverlayRequestFactory.Build(AllOn(), 1.0));

        var notch = result["notch"];
        var panel = result["panel"];
        Assert.True(notch.Bottom <= panel.Y || panel.Bottom <= notch.Y || notch.Right <= panel.X || panel.Right <= notch.X);
    }

    [Fact]
    public void Seitenleiste_Links_Und_Rechts_Sind_Moeglich()
    {
        var work = new Rect(0, 0, 1920, 1080);
        var monitor = new MonitorInfo(0, work, work, 1.0);

        foreach (var right in new[] { false, true })
        {
            var settings = new MonitorOverlaySettings { Taskbar = true, TaskbarVertical = true, TaskbarRight = right, Panel = true };
            var result = Service.Resolve(monitor, OverlayRequestFactory.Build(settings, 1.0));

            Assert.True(result.AllPlaced);
            var bar = result["taskbar"];
            Assert.True(right ? bar.X > work.Width / 2 : bar.X < work.Width / 2);
            AssertNoOverlaps(result);
            AssertInside(result, work);
        }
    }

    [Fact]
    public void Zweiter_Monitor_Mit_Versatz_Wird_Respektiert()
    {
        var work = new Rect(1920, 0, 1920, 1080);
        var monitor = new MonitorInfo(1, work, work, 1.0);
        var result = Service.Resolve(monitor, OverlayRequestFactory.Build(AllOn(), 1.0));

        Assert.True(result.AllPlaced);
        Assert.All(result.Items, item => Assert.True(item.Bounds.X >= work.X));
        AssertInside(result, work);
        AssertNoOverlaps(result);
    }

    [Fact]
    public void Arbeitsbereich_Mit_Taskleiste_Wird_Eingehalten()
    {
        // Windows-Taskleiste unten: rcWork ist kleiner als der Monitor.
        var work = new Rect(0, 0, 1920, 1032);
        var monitor = new MonitorInfo(0, new Rect(0, 0, 1920, 1080), work, 1.0);
        var result = Service.Resolve(monitor, OverlayRequestFactory.Build(AllOn(), 1.0));

        Assert.True(result.AllPlaced);
        AssertInside(result, work);
        AssertNoOverlaps(result);
    }

    [Fact]
    public void Ausgeschaltete_Elemente_Werden_Nicht_Platziert()
    {
        var work = new Rect(0, 0, 1920, 1080);
        var monitor = new MonitorInfo(0, work, work, 1.0);
        var settings = new MonitorOverlaySettings { Taskbar = false, Panel = false, Notch = true, DesktopClock = false };

        var result = Service.Resolve(monitor, OverlayRequestFactory.Build(settings, 1.0));

        Assert.Single(result.Items);
        Assert.NotNull(result.Find("notch"));
    }

    [Fact]
    public void Zu_Grosses_Element_Wird_Als_Nicht_Platziert_Gemeldet()
    {
        var work = new Rect(0, 0, 400, 300);
        var monitor = new MonitorInfo(0, work, work, 1.0);
        var result = Service.Resolve(monitor, new[]
        {
            new OverlayRequest("riesig", OverlayKind.Widget, OverlayAnchor.TopLeft, new Size(800, 600)),
        });

        Assert.False(result.AllPlaced);
        Assert.Contains("riesig", result.Unplaced);
    }

    private static void AssertNoOverlaps(LayoutResult result)
    {
        var items = result.Items.ToList();
        for (var i = 0; i < items.Count; i++)
        {
            for (var j = i + 1; j < items.Count; j++)
            {
                Assert.False(items[i].Bounds.IntersectsWith(items[j].Bounds),
                    $"Überlappung: {items[i].Id} {items[i].Bounds} und {items[j].Id} {items[j].Bounds}");
            }
        }
    }

    private static void AssertInside(LayoutResult result, Rect work)
    {
        foreach (var item in result.Items)
        {
            Assert.True(work.Contains(item.Bounds, 0.5),
                $"{item.Id} {item.Bounds} liegt außerhalb von {work}");
        }
    }
}
