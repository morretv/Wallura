using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Wallura.App.Interop;
using Wallura.App.Services;
using Wallura.App.Views;
using Wallura.Core.Config;
using Wallura.Core.Layout;

namespace Wallura.App.Overlays;

/// <summary>Basis für alle rahmenlosen Overlays: kein Fokus, kein Taskleisteneintrag.</summary>
public abstract class OverlayWindow : Window
{
    private readonly bool _clickThrough;
    private readonly bool _glass;

    protected OverlayWindow(bool clickThrough, bool glass)
    {
        _clickThrough = clickThrough;
        _glass = glass;

        WindowStyle = WindowStyle.None;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        ShowInTaskbar = false;
        Topmost = true;
        ResizeMode = ResizeMode.NoResize;
        ShowActivated = false;
        Focusable = false;
        WindowStartupLocation = WindowStartupLocation.Manual;

        SourceInitialized += (_, _) =>
        {
            var handle = new WindowInteropHelper(this).Handle;
            var style = Native.GetWindowLong(handle, Native.GWL_EXSTYLE);
            Native.SetWindowLong(handle, Native.GWL_EXSTYLE,
                style | Native.WS_EX_NOACTIVATE | Native.WS_EX_TOOLWINDOW);
            WindowEffects.SetClickThrough(handle, _clickThrough);
            if (!_glass)
            {
                WindowEffects.TryDarkTitleBar(handle, true);
            }
        };
    }

    /// <summary>Setzt die physischen Pixel des Layouts in WPF-Koordinaten um.</summary>
    public void Place(Rect bounds, double scale)
    {
        var factor = scale <= 0 ? 1 : scale;
        Left = bounds.X / factor;
        Top = bounds.Y / factor;
        Width = Math.Max(1, bounds.Width / factor);
        Height = Math.Max(1, bounds.Height / factor);
    }
}

/// <summary>Kleine Pille oben mittig – Auslöser für das Kontroll-Panel.</summary>
public sealed class NotchWindow : OverlayWindow
{
    private readonly TextBlock _time;
    private readonly TextBlock _hint;

    public NotchWindow(Action onClick, bool glass) : base(clickThrough: false, glass)
    {
        var panel = new Border
        {
            Background = Ui.Brush("GlassStrongBrush"),
            BorderBrush = Ui.Brush("GlassBorderBrush"),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(20),
            Padding = new Thickness(18, 6, 18, 6),
        };

        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        _time = new TextBlock
        {
            Text = DateTime.Now.ToString("HH:mm"),
            FontFamily = (FontFamily)Application.Current.FindResource("FontDisplay"),
            FontSize = 14,
            FontWeight = FontWeights.SemiBold,
            Foreground = Ui.Brush("TextBrush"),
            VerticalAlignment = VAlign.Center,
        };
        grid.Children.Add(_time);

        _hint = new TextBlock
        {
            Text = "Panel",
            FontSize = 11,
            Foreground = Ui.Brush("MutedBrush"),
            VerticalAlignment = VAlign.Center,
            Margin = new Thickness(12, 0, 0, 0),
        };
        Grid.SetColumn(_hint, 1);
        grid.Children.Add(_hint);

        panel.Child = grid;
        Content = panel;

        MouseLeftButtonUp += (_, _) => onClick();
        var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        timer.Tick += (_, _) => _time.Text = DateTime.Now.ToString("HH:mm");
        timer.Start();
    }
}

/// <summary>Schwebende Leiste: Uhr, Medien, offene Programme, Status.</summary>
public sealed class TaskbarWindow : OverlayWindow
{
    private readonly AppServices _services;
    private readonly StackPanel _apps = new() { Orientation = Orientation.Horizontal };
    private readonly TextBlock _clock;
    private readonly TextBlock _media;

    public TaskbarWindow(AppServices services, bool vertical, bool glass) : base(clickThrough: false, glass)
    {
        _services = services;

        var shell = new Border
        {
            Background = Ui.Brush("GlassStrongBrush"),
            BorderBrush = Ui.Brush("GlassBorderBrush"),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(vertical ? 22 : 16),
            Padding = new Thickness(vertical ? 8 : 14, vertical ? 14 : 6, vertical ? 8 : 14, vertical ? 14 : 6),
        };

        var layout = new StackPanel
        {
            Orientation = vertical ? Orientation.Vertical : Orientation.Horizontal,
            VerticalAlignment = VAlign.Center,
        };

        var start = new Border
        {
            Width = 26,
            Height = 26,
            CornerRadius = new CornerRadius(8),
            Background = Ui.Brush("AccentBrush"),
            Child = Ui.Icon("\uE8FD", 13, Ui.Brush("AccentDarkBrush")),
            Margin = new Thickness(0, 0, vertical ? 0 : 10, vertical ? 10 : 0),
        };
        layout.Children.Add(start);
        layout.Children.Add(_apps);

        _media = new TextBlock
        {
            Text = "",
            Style = Ui.Style("Muted"),
            FontSize = 11,
            MaxWidth = 170,
            TextTrimming = TextTrimming.CharacterEllipsis,
            VerticalAlignment = VAlign.Center,
            Margin = new Thickness(vertical ? 0 : 12, vertical ? 8 : 0, 0, 0),
        };
        layout.Children.Add(_media);

        _clock = new TextBlock
        {
            Text = DateTime.Now.ToString("HH:mm"),
            FontWeight = FontWeights.SemiBold,
            FontSize = 12.5,
            Foreground = Ui.Brush("TextBrush"),
            VerticalAlignment = VAlign.Center,
            Margin = new Thickness(vertical ? 0 : 12, vertical ? 8 : 0, 0, 0),
        };
        layout.Children.Add(_clock);

        shell.Child = layout;
        Content = shell;

        RefreshApps();
        var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(3) };
        timer.Tick += (_, _) =>
        {
            _clock.Text = DateTime.Now.ToString("HH:mm");
            var media = services.Media.Current;
            _media.Text = media.HasMedia ? $"{media.Title} · {media.Artist}" : "";
        };
        timer.Start();
    }

    private void RefreshApps()
    {
        _apps.Children.Clear();
        try
        {
            var shown = 0;
            Native.EnumWindows((hwnd, _) =>
            {
                if (shown >= 5 || hwnd == IntPtr.Zero)
                {
                    return true;
                }

                Native.GetWindowThreadProcessId(hwnd, out var pid);
                if (pid == 0 || pid == Environment.ProcessId)
                {
                    return true;
                }

                try
                {
                    using var process = Process.GetProcessById((int)pid);
                    if (process.MainWindowHandle == IntPtr.Zero || string.IsNullOrWhiteSpace(process.MainWindowTitle))
                    {
                        return true;
                    }

                    var button = new Border
                    {
                        Width = 22,
                        Height = 22,
                        CornerRadius = new CornerRadius(7),
                        Margin = new Thickness(0, 0, 6, 6),
                        Background = Ui.Brush("SurfaceAltBrush"),
                        ToolTip = process.MainWindowTitle,
                        Child = new TextBlock
                        {
                            Text = process.ProcessName.Length > 0 ? process.ProcessName[..1].ToUpperInvariant() : "?",
                            FontSize = 10,
                            FontWeight = FontWeights.SemiBold,
                            Foreground = Ui.Brush("AccentSoftBrush"),
                            HorizontalAlignment = HAlign.Center,
                            VerticalAlignment = VAlign.Center,
                        },
                    };
                    _apps.Children.Add(button);
                    shown++;
                }
                catch (Exception)
                {
                }

                return true;
            }, IntPtr.Zero);
        }
        catch (Exception ex)
        {
            _services.Log("Taskleiste", ex);
        }
    }
}

/// <summary>Reine Anzeige: Musik, Akku, Ping oder Uhr. Nimmt keine Mausklicks an.</summary>
public sealed class WidgetWindow : OverlayWindow
{
    public WidgetWindow(string kind, AppServices services, bool glass) : base(clickThrough: true, glass)
    {
        var panel = new Border
        {
            Background = Ui.Brush("GlassBrush"),
            BorderBrush = Ui.Brush("GlassBorderBrush"),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(16),
            Padding = new Thickness(14),
        };

        var content = new StackPanel();
        panel.Child = content;
        Content = panel;

        var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        timer.Tick += (_, _) => Update(kind, services, content);
        Update(kind, services, content);
        timer.Start();
    }

    private static void Update(string kind, AppServices services, StackPanel content)
    {
        content.Children.Clear();

        switch (kind)
        {
            case "music":
            {
                var media = services.Media.Current;
                content.Children.Add(new TextBlock
                {
                    Text = "\uE8D6",
                    FontFamily = (FontFamily)Application.Current.FindResource("FontIcons"),
                    FontSize = 18,
                    Foreground = Ui.Brush("AccentBrush"),
                });
                content.Children.Add(new TextBlock
                {
                    Text = media.HasMedia ? media.Title : "Kein Player",
                    FontSize = 14,
                    FontWeight = FontWeights.SemiBold,
                    TextTrimming = TextTrimming.CharacterEllipsis,
                    Margin = new Thickness(0, 8, 0, 2),
                });
                content.Children.Add(Ui.Muted(media.HasMedia ? media.Artist : "Musik starten, um sie hier zu sehen."));
                var bar = new ProgressBar
                {
                    Minimum = 0,
                    Maximum = 1,
                    Value = media.Progress,
                    Height = 4,
                    Margin = new Thickness(0, 10, 0, 0),
                    Foreground = Ui.Brush("CoralBrush"),
                    Background = Ui.Brush("SurfaceAltBrush"),
                };
                content.Children.Add(bar);
                break;
            }
            case "battery":
            {
                var battery = services.Status.Battery();
                content.Children.Add(Ui.Muted("Akku"));
                content.Children.Add(new TextBlock
                {
                    Text = battery.HasBattery ? $"{battery.Percent} %" : "Kein Akku",
                    FontFamily = (FontFamily)Application.Current.FindResource("FontDisplay"),
                    FontSize = 30,
                    FontWeight = FontWeights.SemiBold,
                    Foreground = Ui.Brush("AccentSoftBrush"),
                });
                content.Children.Add(Ui.Muted(battery.HasBattery
                    ? battery.Charging ? "Wird geladen" : "Im Akkubetrieb"
                    : "Dieser PC hat keinen Akku."));
                break;
            }
            case "ping":
            {
                content.Children.Add(Ui.Muted("Latenz"));
                content.Children.Add(new TextBlock
                {
                    Text = "…",
                    FontSize = 30,
                    FontWeight = FontWeights.SemiBold,
                    Foreground = Ui.Brush("MutedBrush"),
                });
                _ = services.Status.PingAsync(Json.Str(services.Config.Widgets, "ping_host", "1.1.1.1:443"))
                    .ContinueWith(task =>
                    {
                        var result = task.Result;
                        Application.Current.Dispatcher.Invoke(() =>
                        {
                            if (content.Children.Count < 2 || content.Children[1] is not TextBlock value)
                            {
                                return;
                            }

                            value.Text = result.Ok ? $"{result.Milliseconds} ms" : "—";
                            value.Foreground = result.Ok
                                ? result.Milliseconds < 60
                                    ? Ui.Brush("AccentBrush")
                                    : result.Milliseconds < 150
                                        ? Ui.Brush("WarningBrush")
                                        : Ui.Brush("DangerBrush")
                                : Ui.Brush("MutedBrush");
                        });
                    });
                content.Children.Add(Ui.Muted(Json.Str(services.Config.Widgets, "ping_host", "1.1.1.1:443")));
                break;
            }
            default:
            {
                var now = DateTime.Now;
                content.Children.Add(new TextBlock
                {
                    Text = now.ToString("HH:mm"),
                    FontFamily = (FontFamily)Application.Current.FindResource("FontDisplay"),
                    FontSize = 34,
                    FontWeight = FontWeights.SemiBold,
                });
                content.Children.Add(new TextBlock
                {
                    Text = now.ToString("dddd"),
                    Style = Ui.Style("Muted"),
                });
                content.Children.Add(new TextBlock
                {
                    Text = now.ToString("d. MMMM yyyy"),
                    Style = Ui.Style("Muted"),
                });
                break;
            }
        }
    }
}

/// <summary>
/// Verwaltet alle Overlay-Fenster: erzeugt sie aus den Einstellungen, platziert sie
/// über den getesteten Layout-Dienst und versteckt sie bei Vollbild-Apps.
/// </summary>
public sealed class OverlayHost : IDisposable
{
    private readonly AppServices _services;
    private readonly List<Window> _windows = new();
    private readonly DispatcherTimer _watch;
    private PanelWindow? _panel;

    public OverlayHost(AppServices services)
    {
        _services = services;
        _watch = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        _watch.Tick += (_, _) => Tick();
        _watch.Start();
        Rebuild();
    }

    public bool PanelOpen => _panel is { IsVisible: true };

    public void TogglePanel()
    {
        if (_panel is null)
        {
            Rebuild();
        }

        if (_panel is null)
        {
            return;
        }

        if (_panel.IsVisible)
        {
            _panel.Hide();
        }
        else
        {
            _panel.Show();
            _panel.Activate();
            _panel.FocusFirstTab();
        }
    }

    public void Rebuild()
    {
        foreach (var window in _windows)
        {
            try
            {
                window.Close();
            }
            catch (Exception)
            {
            }
        }

        _windows.Clear();
        _panel = null;

        var glass = _services.Config.Appearance != "Einfach";
        var barMonitor = Json.Int(_services.Config.Bar, "monitor", 0);
        var notchMonitor = Json.Int(_services.Config.Notch, "monitor", 0);
        var widgetMonitors = MonitorList(_services.Config.Widgets);

        foreach (var monitor in MonitorService.All())
        {
            var settings = new MonitorOverlaySettings
            {
                Notch = Json.Bool(_services.Config.Notch, "on", false) && monitor.Index == notchMonitor,
                Taskbar = Json.Bool(_services.Config.Bar, "on", false) && monitor.Index == barMonitor,
                TaskbarVertical = Json.Str(_services.Config.Bar, "side", "Aus") != "Aus",
                TaskbarRight = Json.Str(_services.Config.Bar, "side", "Aus") == "Rechts",
                Panel = Json.Bool(_services.Config.Notch, "on", false) && monitor.Index == notchMonitor,
                MusicWidget = Json.Bool(_services.Config.Widgets, "music", false) && widgetMonitors.Contains(monitor.Index),
                BatteryWidget = Json.Bool(_services.Config.Widgets, "battery", false) && widgetMonitors.Contains(monitor.Index),
                PingWidget = Json.Bool(_services.Config.Widgets, "ping", false) && widgetMonitors.Contains(monitor.Index),
                ClockWidget = false,
                DesktopClock = Json.Bool(_services.Config.Desk, "clock", true) && monitor.Index == 0,
            };

            var layout = new OverlayLayoutService().Resolve(monitor,
                OverlayRequestFactory.Build(settings, monitor.DpiScale));

            foreach (var placement in layout.Items)
            {
                var window = Create(placement.Id, settings, glass, monitor.Index);
                if (window is null)
                {
                    continue;
                }

                PlaceWindow(window, placement.Bounds, monitor.DpiScale);

                // Das Panel ist zugeklappt: es belegt seinen Platz im Layout, wird aber
                // erst über die Notch oder den Hotkey sichtbar.
                if (window is PanelWindow panel)
                {
                    _panel = panel;
                    _windows.Add(window);
                    continue;
                }

                window.Show();
                _windows.Add(window);
            }
        }
    }

    private static void PlaceWindow(Window window, Rect bounds, double scale)
    {
        var factor = scale <= 0 ? 1 : scale;
        window.Left = bounds.X / factor;
        window.Top = bounds.Y / factor;
        window.Width = Math.Max(1, bounds.Width / factor);
        window.Height = Math.Max(1, bounds.Height / factor);
    }

    private Window? Create(string id, MonitorOverlaySettings settings, bool glass, int monitor)
    {
        return id switch
        {
            "notch" => new NotchWindow(TogglePanel, glass),
            "taskbar" => new TaskbarWindow(_services, settings.TaskbarVertical, glass),
            "panel" => new PanelWindow(_services),
            "widget-music" => new WidgetWindow("music", _services, glass),
            "widget-battery" => new WidgetWindow("battery", _services, glass),
            "widget-ping" => new WidgetWindow("ping", _services, glass),
            "widget-clock" => new WidgetWindow("clock", _services, glass),
            "desktop-clock" => new WidgetWindow("clock", _services, glass),
            _ => null,
        };
    }

    private static HashSet<int> MonitorList(JsonObject widgets)
    {
        var set = new HashSet<int>();
        if (widgets["monitors"] is System.Text.Json.Nodes.JsonArray array)
        {
            foreach (var node in array)
            {
                if (node is System.Text.Json.Nodes.JsonValue value && value.TryGetValue<int>(out var index))
                {
                    set.Add(index);
                }
            }
        }

        if (set.Count == 0)
        {
            set.Add(0);
        }

        return set;
    }

    private bool _hiddenByFullscreen;

    private void Tick()
    {
        var fullscreen = FullscreenActive();
        if (fullscreen == _hiddenByFullscreen)
        {
            return;
        }

        _hiddenByFullscreen = fullscreen;
        foreach (var window in _windows)
        {
            if (window is PanelWindow && !fullscreen)
            {
                continue;
            }

            if (fullscreen)
            {
                window.Hide();
            }
            else
            {
                window.Show();
            }
        }
    }

    private static bool FullscreenActive()
    {
        try
        {
            var foreground = Native.GetForegroundWindow();
            if (foreground == IntPtr.Zero)
            {
                return false;
            }

            Native.GetWindowThreadProcessId(foreground, out var pid);
            if (pid == Environment.ProcessId)
            {
                return false;
            }

            Native.GetWindowRect(foreground, out var rect);
            return MonitorService.All().Any(m =>
                rect.Left <= m.Bounds.X && rect.Top <= m.Bounds.Y
                && rect.Right >= m.Bounds.Right && rect.Bottom >= m.Bounds.Bottom);
        }
        catch (Exception)
        {
            return false;
        }
    }

    public void Dispose()
    {
        _watch.Stop();
        foreach (var window in _windows)
        {
            try
            {
                window.Close();
            }
            catch (Exception)
            {
            }
        }

        _windows.Clear();
    }
}
