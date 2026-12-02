using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shapes;
using System.Windows.Threading;
using Microsoft.Win32;
using Wallura.App.Interop;
using Wallura.App.Services;
using Wallura.App.Views;
using Wallura.Core.Config;

namespace Wallura.App.Overlays;

public partial class PanelWindow : Window
{
    private static readonly string[] Tabs =
    {
        "Steuerung", "Heute", "Statistik", "Zwischenablage", "Apps", "Wallpaper", "Energie",
    };

    private readonly AppServices _services;
    private readonly List<RadioButton> _tabButtons = new();
    private readonly DispatcherTimer _refresh;
    private int _selectedTab;
    private DispatcherTimer? _timer;
    private TimeSpan _remaining = TimeSpan.FromMinutes(25);

    public PanelWindow(AppServices services)
    {
        _services = services;
        InitializeComponent();

        BuildTabs();
        Select(0);

        _refresh = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        _refresh.Tick += (_, _) =>
        {
            if (IsVisible && _selectedTab is 0 or 2)
            {
                Select(_selectedTab);
            }
        };
        _refresh.Start();

        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape)
            {
                Hide();
                e.Handled = true;
            }
        };

        Deactivated += (_, _) =>
        {
            // Klick daneben schließt das Panel.
            if (!IsMouseOver)
            {
                Hide();
            }
        };

        SourceInitialized += (_, _) =>
        {
            var handle = new WindowInteropHelper(this).Handle;
            var style = Native.GetWindowLong(handle, Native.GWL_EXSTYLE);
            Native.SetWindowLong(handle, Native.GWL_EXSTYLE, style | Native.WS_EX_TOOLWINDOW);
            WindowEffects.TryRoundedCorners(handle);
        };
    }

    public void FocusFirstTab() => _tabButtons.FirstOrDefault()?.Focus();

    private void BuildTabs()
    {
        TabBar.Children.Clear();
        _tabButtons.Clear();

        for (var i = 0; i < Tabs.Length; i++)
        {
            var index = i;
            var button = new RadioButton
            {
                Content = Tabs[i],
                GroupName = "PanelTabs",
                Style = Ui.Style("NavButton"),
                Margin = new Thickness(0, 0, 4, 0),
                Padding = new Thickness(10, 6, 10, 6),
                FontSize = 12.5,
            };
            button.Checked += (_, _) => Select(index);
            TabBar.Children.Add(button);
            _tabButtons.Add(button);
        }
    }

    private void Select(int index)
    {
        _selectedTab = index;
        if (index < _tabButtons.Count && _tabButtons[index].IsChecked != true)
        {
            _tabButtons[index].IsChecked = true;
        }

        TabHost.Content = index switch
        {
            0 => BuildControl(),
            1 => BuildToday(),
            2 => BuildStats(),
            3 => BuildClipboard(),
            4 => BuildApps(),
            5 => BuildWallpaper(),
            _ => BuildPower(),
        };
    }

    // ================= Steuerung =================
    private UIElement BuildControl()
    {
        var panel = new StackPanel();

        var tiles = new Grid { Margin = new Thickness(0, 6, 0, 8) };
        for (var i = 0; i < 3; i++)
        {
            tiles.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        }

        var wifi = Tile("\uE701", "WLAN", "…", () => Open("ms-settings:network-wifi"));
        var bluetooth = Tile("\uE702", "Bluetooth", "…", () => Open("ms-settings:bluetooth"));
        var audio = Tile("\uE767", "Audio", "…", () => Open("ms-settings:sound"));

        Grid.SetColumn(wifi, 0);
        Grid.SetColumn(bluetooth, 1);
        Grid.SetColumn(audio, 2);
        wifi.Margin = new Thickness(0, 0, 8, 0);
        bluetooth.Margin = new Thickness(0, 0, 8, 0);
        tiles.Children.Add(wifi);
        tiles.Children.Add(bluetooth);
        tiles.Children.Add(audio);
        panel.Children.Add(tiles);

        _ = FillRadioAsync(wifi, bluetooth);
        var audioState = _services.Status.Audio();
        SetSubtitle(audio, string.IsNullOrEmpty(audioState.Device) ? "Kein Gerät" : audioState.Device);

        var toggles = new Grid { Margin = new Thickness(0, 0, 0, 10) };
        toggles.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        toggles.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

        var night = WideTile("\uE708", "Nachtlicht", "Einstellungen öffnen", () => Open("ms-settings:nightlight"));
        var dark = WideTile("\uE793", "Dunkelmodus", IsDarkMode() ? "An" : "Aus", ToggleDarkMode);
        night.Margin = new Thickness(0, 0, 8, 0);
        Grid.SetColumn(night, 0);
        Grid.SetColumn(dark, 1);
        toggles.Children.Add(night);
        toggles.Children.Add(dark);
        panel.Children.Add(toggles);

        var volumeRow = new Grid { Margin = new Thickness(0, 4, 0, 12) };
        volumeRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        volumeRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        volumeRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        volumeRow.Children.Add(Ui.Icon("\uE767", 16, Ui.Brush("AccentBrush")));

        var percent = new TextBlock
        {
            Text = $"{_services.Config.Volume} %",
            FontSize = 12,
            Foreground = Ui.Brush("MutedBrush"),
            Margin = new Thickness(10, 0, 0, 0),
            VerticalAlignment = VAlign.Center,
        };
        var slider = new Slider
        {
            Minimum = 0,
            Maximum = 100,
            Value = _services.Config.Volume,
            Margin = new Thickness(12, 0, 12, 0),
            VerticalAlignment = VAlign.Center,
        };
        slider.ValueChanged += (_, e) =>
        {
            var value = (int)e.NewValue;
            percent.Text = $"{value} %";
            _services.Config.Volume = value;
            _services.Status.SetVolume(value);
        };
        Grid.SetColumn(slider, 1);
        volumeRow.Children.Add(slider);
        Grid.SetColumn(percent, 2);
        volumeRow.Children.Add(percent);
        panel.Children.Add(volumeRow);

        panel.Children.Add(BuildMediaCard());
        return panel;
    }

    private Border Tile(string glyph, string title, string subtitle, Action click)
    {
        var content = new Grid();
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var icon = new Border
        {
            Width = 34,
            Height = 34,
            CornerRadius = new CornerRadius(17),
            Background = Ui.Brush("AccentDarkBrush"),
            Child = Ui.Icon(glyph, 15, Ui.Brush("AccentSoftBrush")),
        };
        content.Children.Add(icon);

        var texts = new StackPanel { Margin = new Thickness(10, 0, 0, 0), VerticalAlignment = VAlign.Center };
        texts.Children.Add(new TextBlock
        {
            Text = title,
            FontSize = 13.5,
            FontWeight = FontWeights.SemiBold,
            Foreground = Ui.Brush("AccentDarkBrush"),
        });
        var sub = new TextBlock
        {
            Text = subtitle,
            FontSize = 10.5,
            Foreground = Ui.Brush("AccentDarkBrush"),
            Opacity = 0.7,
            TextTrimming = TextTrimming.CharacterEllipsis,
            MaxWidth = 130,
        };
        texts.Children.Add(sub);
        Grid.SetColumn(texts, 1);
        content.Children.Add(texts);

        var arrow = Ui.Icon("\uE76C", 11, Ui.Brush("AccentDarkBrush"));
        Grid.SetColumn(arrow, 2);
        content.Children.Add(arrow);

        var border = new Border
        {
            Background = Ui.Brush("AccentSoftBrush"),
            CornerRadius = new CornerRadius(16),
            Padding = new Thickness(12),
            Cursor = Cursors.Hand,
            Child = content,
            Tag = sub,
        };
        border.MouseLeftButtonUp += (_, _) => click();
        return border;
    }

    private static void SetSubtitle(Border tile, string text)
    {
        if (tile.Tag is TextBlock block)
        {
            block.Text = text;
        }
    }

    private Border WideTile(string glyph, string title, string subtitle, Action click)
    {
        var content = new StackPanel { Orientation = Orientation.Horizontal };
        content.Children.Add(Ui.Icon(glyph, 15, Ui.Brush("TextBrush")));
        var texts = new StackPanel { Margin = new Thickness(10, 0, 0, 0) };
        texts.Children.Add(new TextBlock { Text = title, FontSize = 12.5, FontWeight = FontWeights.SemiBold });
        texts.Children.Add(new TextBlock
        {
            Text = subtitle,
            FontSize = 10,
            Foreground = Ui.Brush("MutedBrush"),
        });
        content.Children.Add(texts);

        var border = new Border
        {
            Background = Ui.Brush("SurfaceAltBrush"),
            BorderBrush = Ui.Brush("BorderBrush"),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(14),
            Padding = new Thickness(12, 10, 12, 10),
            Cursor = Cursors.Hand,
            Child = content,
        };
        border.MouseLeftButtonUp += (_, _) => click();
        return border;
    }

    private async Task FillRadioAsync(Border wifi, Border bluetooth)
    {
        try
        {
            var wifiState = await _services.Status.WifiAsync();
            SetSubtitle(wifi, !wifiState.Supported ? "Nicht verfügbar" : wifiState.On ? "An" : "Aus");

            var btState = await _services.Status.BluetoothAsync();
            SetSubtitle(bluetooth, !btState.Supported ? "Nicht verfügbar" : btState.On ? "An" : "Aus");
        }
        catch (Exception ex)
        {
            _services.Log("Funk", ex);
        }
    }

    private UIElement BuildMediaCard()
    {
        var media = _services.Media.Current;

        var card = new Border
        {
            Background = new SolidColorBrush(Color.FromRgb(72, 22, 26)),
            CornerRadius = new CornerRadius(18),
            Padding = new Thickness(14),
            Margin = new Thickness(0, 4, 0, 4),
        };

        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var cover = new Border
        {
            Width = 64,
            Height = 64,
            CornerRadius = new CornerRadius(12),
            Background = new SolidColorBrush(Color.FromRgb(108, 34, 38)),
            Child = Ui.Icon("\uE8D6", 22, Ui.Brush("CoralBrush")),
        };
        grid.Children.Add(cover);

        var texts = new StackPanel { Margin = new Thickness(12, 0, 12, 0), VerticalAlignment = VAlign.Center };
        texts.Children.Add(new TextBlock
        {
            Text = media.HasMedia ? media.Title : "Kein Player",
            FontSize = 14,
            FontWeight = FontWeights.SemiBold,
            Foreground = Brushes.White,
            TextTrimming = TextTrimming.CharacterEllipsis,
        });
        texts.Children.Add(new TextBlock
        {
            Text = media.HasMedia ? media.Artist : "Musik starten, um sie hier zu steuern.",
            FontSize = 11.5,
            Foreground = Ui.Brush("CoralBrush"),
            TextTrimming = TextTrimming.CharacterEllipsis,
        });

        var progress = new Grid { Margin = new Thickness(0, 8, 0, 0) };
        progress.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        progress.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var bar = new ProgressBar
        {
            Minimum = 0,
            Maximum = 1,
            Value = media.Progress,
            Height = 4,
            Foreground = Ui.Brush("CoralBrush"),
            Background = new SolidColorBrush(Color.FromArgb(60, 255, 255, 255)),
        };
        progress.Children.Add(bar);
        var time = new TextBlock
        {
            Text = media.HasMedia
                ? $"{media.Position:mm\\:ss} / {media.Duration:mm\\:ss}"
                : "",
            FontSize = 10,
            Foreground = Brushes.White,
            Opacity = 0.7,
            Margin = new Thickness(8, 0, 0, 0),
        };
        Grid.SetColumn(time, 1);
        progress.Children.Add(time);
        texts.Children.Add(progress);
        Grid.SetColumn(texts, 1);
        grid.Children.Add(texts);

        var buttons = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VAlign.Center };
        buttons.Children.Add(MediaButton("\uE892", async () => await _services.Media.PreviousAsync()));
        buttons.Children.Add(MediaButton(media.IsPlaying ? "\uE769" : "\uE768",
            async () => await _services.Media.TogglePlayPauseAsync(), primary: true));
        buttons.Children.Add(MediaButton("\uE893", async () => await _services.Media.NextAsync()));
        Grid.SetColumn(buttons, 2);
        grid.Children.Add(buttons);

        card.Child = grid;
        return card;
    }

    private Button MediaButton(string glyph, Func<Task> action, bool primary = false)
    {
        var button = new Button
        {
            Content = glyph,
            FontFamily = (FontFamily)Application.Current.FindResource("FontIcons"),
            FontSize = 12,
            Width = primary ? 42 : 32,
            Height = 30,
            Margin = new Thickness(4, 0, 0, 0),
            Foreground = primary ? Ui.Brush("AccentDarkBrush") : Brushes.White,
            Background = primary ? Ui.Brush("CoralBrush") : new SolidColorBrush(Color.FromArgb(40, 255, 255, 255)),
            BorderThickness = new Thickness(0),
            Cursor = Cursors.Hand,
            Style = Ui.Style("IconButton"),
        };
        button.Width = primary ? 42 : 32;
        button.Foreground = primary ? Ui.Brush("AccentDarkBrush") : Brushes.White;
        button.Background = primary ? Ui.Brush("CoralBrush") : new SolidColorBrush(Color.FromArgb(40, 255, 255, 255));
        button.Click += async (_, _) => await action();
        return button;
    }

    // ================= Heute =================
    private UIElement BuildToday()
    {
        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(0.8, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.6, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.1, GridUnitType.Star) });

        var now = DateTime.Now;

        var left = new StackPanel();
        left.Children.Add(new TextBlock
        {
            Text = now.Day.ToString(),
            FontFamily = (FontFamily)Application.Current.FindResource("FontDisplay"),
            FontSize = 44,
            FontWeight = FontWeights.SemiBold,
            Foreground = Ui.Brush("AccentSoftBrush"),
        });
        left.Children.Add(new TextBlock
        {
            Text = now.ToString("MMMM"),
            FontSize = 13,
            Foreground = Ui.Brush("MutedBrush"),
        });
        left.Children.Add(new TextBlock
        {
            Text = "— °C",
            FontSize = 22,
            FontWeight = FontWeights.SemiBold,
            Margin = new Thickness(0, 16, 0, 0),
        });
        left.Children.Add(Ui.Muted("Wetter: Ort in den Einstellungen"));
        grid.Children.Add(left);

        var middle = new StackPanel { Margin = new Thickness(16, 0, 16, 0) };
        middle.Children.Add(new TextBlock { Text = "Diese Woche", FontSize = 14, FontWeight = FontWeights.SemiBold });
        middle.Children.Add(Ui.Muted(DateRange(now)));

        var week = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 8, 0, 12) };
        var monday = now.AddDays(-(((int)now.DayOfWeek + 6) % 7));
        for (var i = 0; i < 7; i++)
        {
            var day = monday.AddDays(i);
            var isToday = day.Date == now.Date;
            week.Children.Add(new Border
            {
                Background = isToday ? Ui.Brush("AccentBrush") : Ui.Brush("SurfaceAltBrush"),
                CornerRadius = new CornerRadius(10),
                Padding = new Thickness(7, 5, 7, 5),
                Margin = new Thickness(0, 0, 4, 0),
                Child = new TextBlock
                {
                    Text = day.ToString("dd")[..2],
                    FontSize = 11,
                    FontWeight = isToday ? FontWeights.SemiBold : FontWeights.Normal,
                    Foreground = isToday ? Ui.Brush("AccentDarkBrush") : Ui.Brush("MutedBrush"),
                },
            });
        }

        middle.Children.Add(week);

        var eventCard = new Border
        {
            Background = Ui.Brush("SurfaceAltBrush"),
            CornerRadius = new CornerRadius(12),
            Padding = new Thickness(12),
            Margin = new Thickness(0, 0, 0, 12),
        };
        var eventRow = new StackPanel { Orientation = Orientation.Horizontal };
        eventRow.Children.Add(new Border
        {
            Width = 3,
            Height = 32,
            CornerRadius = new CornerRadius(2),
            Background = Ui.Brush("DangerBrush"),
            Margin = new Thickness(0, 0, 10, 0),
        });
        var eventText = new StackPanel();
        eventText.Children.Add(new TextBlock { Text = "Nichts geplant", FontSize = 12.5 });
        eventText.Children.Add(Ui.Muted("Dein Kalender ist leer"));
        eventRow.Children.Add(eventText);
        eventCard.Child = eventRow;
        middle.Children.Add(eventCard);

        middle.Children.Add(BuildTimer());
        grid.Children.Add(middle);

        var right = new StackPanel();
        right.Children.Add(new TextBlock { Text = "Heute", FontSize = 14, FontWeight = FontWeights.SemiBold });
        right.Children.Add(BuildTasks());
        grid.Children.Add(right);

        Grid.SetColumn(middle, 1);
        Grid.SetColumn(right, 2);
        return grid;
    }

    private static string DateRange(DateTime now)
    {
        var monday = now.AddDays(-(((int)now.DayOfWeek + 6) % 7));
        var sunday = monday.AddDays(6);
        return $"{monday:d. MMM} – {sunday:d. MMM yyyy}";
    }

    private UIElement BuildTimer()
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal };

        var ring = new Grid { Width = 72, Height = 72, Margin = new Thickness(0, 0, 12, 0) };
        ring.Children.Add(new Ellipse
        {
            Stroke = Ui.Brush("SurfaceAltBrush"),
            StrokeThickness = 6,
        });
        var label = new TextBlock
        {
            Text = _remaining.ToString(@"mm\:ss"),
            FontSize = 16,
            FontWeight = FontWeights.SemiBold,
            Foreground = Ui.Brush("WarningBrush"),
            HorizontalAlignment = HAlign.Center,
            VerticalAlignment = VAlign.Center,
        };
        ring.Children.Add(label);
        row.Children.Add(ring);

        var controls = new StackPanel();
        var chips = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 6) };
        foreach (var minutes in new[] { 5, 10, 15, 25, 45 })
        {
            var value = minutes;
            var chip = new Button
            {
                Content = value.ToString(),
                FontSize = 10.5,
                Padding = new Thickness(6, 3, 6, 3),
                Margin = new Thickness(0, 0, 4, 0),
                Background = Ui.Brush("SurfaceAltBrush"),
                Foreground = Ui.Brush("MutedBrush"),
                BorderThickness = new Thickness(0),
                Cursor = Cursors.Hand,
            };
            chip.Click += (_, _) =>
            {
                _remaining = TimeSpan.FromMinutes(value);
                label.Text = _remaining.ToString(@"mm\:ss");
            };
            chips.Children.Add(chip);
        }

        controls.Children.Add(chips);

        var buttons = new StackPanel { Orientation = Orientation.Horizontal };
        var start = Ui.Button("Start", "PrimaryButton", (_, _) => ToggleTimer(label), 11.5);
        start.Padding = new Thickness(12, 5, 12, 5);
        buttons.Children.Add(start);
        var reset = Ui.Button("Zurücksetzen", "GhostButton", (_, _) =>
        {
            _timer?.Stop();
            _remaining = TimeSpan.FromMinutes(25);
            label.Text = _remaining.ToString(@"mm\:ss");
        }, 11.5);
        reset.Padding = new Thickness(12, 5, 12, 5);
        reset.Margin = new Thickness(6, 0, 0, 0);
        buttons.Children.Add(reset);
        controls.Children.Add(buttons);

        row.Children.Add(controls);
        return row;
    }

    private void ToggleTimer(TextBlock label)
    {
        if (_timer is { IsEnabled: true })
        {
            _timer.Stop();
            return;
        }

        _timer ??= new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _timer.Tick -= TimerTick;
        _timer.Tick += TimerTick;
        _timer.Start();

        void TimerTick(object? sender, EventArgs e)
        {
            _remaining -= TimeSpan.FromSeconds(1);
            if (_remaining <= TimeSpan.Zero)
            {
                _remaining = TimeSpan.Zero;
                _timer?.Stop();
                StatusLine.Text = "Timer abgelaufen.";
            }

            label.Text = _remaining.ToString(@"mm\:ss");
        }
    }

    private UIElement BuildTasks()
    {
        var panel = new StackPanel();
        var list = new StackPanel { Margin = new Thickness(0, 6, 0, 6) };

        foreach (var node in Tasks())
        {
            if (node is not JsonObject task)
            {
                continue;
            }

            var row = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 2, 0, 2) };
            var check = new CheckBox
            {
                IsChecked = Json.Bool(task, "done", false),
                VerticalAlignment = VAlign.Center,
                Margin = new Thickness(0, 0, 8, 0),
            };
            check.Checked += (_, _) => { task["done"] = true; _services.SaveConfig(); };
            check.Unchecked += (_, _) => { task["done"] = false; _services.SaveConfig(); };
            row.Children.Add(check);
            row.Children.Add(new TextBlock
            {
                Text = Json.Str(task, "text", ""),
                FontSize = 12,
                VerticalAlignment = VAlign.Center,
                TextWrapping = TextWrapping.Wrap,
                MaxWidth = 180,
            });
            list.Children.Add(row);
        }

        if (list.Children.Count == 0)
        {
            list.Children.Add(Ui.Muted("Noch keine Aufgaben."));
        }

        panel.Children.Add(list);

        var addRow = new Grid();
        addRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        addRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var input = Ui.Input();
        input.FontSize = 12;
        input.KeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter)
            {
                AddTask(input.Text);
                Select(1);
            }
        };
        addRow.Children.Add(input);
        var plus = Ui.Button("+", "PrimaryButton", (_, _) =>
        {
            AddTask(input.Text);
            Select(1);
        }, 13);
        plus.Padding = new Thickness(10, 4, 10, 4);
        plus.Margin = new Thickness(6, 0, 0, 0);
        Grid.SetColumn(plus, 1);
        addRow.Children.Add(plus);
        panel.Children.Add(addRow);
        return panel;
    }

    private JsonArray Tasks()
    {
        if (_services.Config.Root["tasks"] is JsonArray existing)
        {
            return existing;
        }

        var created = new JsonArray();
        _services.Config.Root["tasks"] = created;
        return created;
    }

    private void AddTask(string text)
    {
        var value = string.Join(" ", text.Split(' ', StringSplitOptions.RemoveEmptyEntries));
        if (string.IsNullOrWhiteSpace(value))
        {
            return;
        }

        Tasks().Add(new JsonObject { ["text"] = value, ["done"] = false });
        _services.SaveConfig();
        StatusLine.Text = "Aufgabe hinzugefügt.";
    }

    // ================= Statistik =================
    private UIElement BuildStats()
    {
        var memory = _services.Status.Memory();
        var cpu = _services.Status.CpuPercent();

        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.4, GridUnitType.Star) });

        var rings = new StackPanel();
        var row = new StackPanel { Orientation = Orientation.Horizontal };
        row.Children.Add(Ring(memory.Percent, $"{memory.Percent:0} %", "RAM",
            $"{memory.UsedGb:0.0} / {memory.TotalGb:0.0} GB", $"{memory.FreeGb:0.0} GB frei"));
        var cpuRing = Ring(cpu, $"{cpu:0} %", "CPU", "Windows", "Live");
        cpuRing.Margin = new Thickness(14, 0, 0, 0);
        row.Children.Add(cpuRing);
        rings.Children.Add(row);

        var uptime = _services.Status.Uptime();
        rings.Children.Add(new TextBlock
        {
            Text = $"Laufzeit · {(int)uptime.TotalHours} h {uptime.Minutes} min",
            Style = Ui.Style("Muted"),
            Margin = new Thickness(0, 12, 0, 0),
        });
        grid.Children.Add(rings);

        var right = new StackPanel { Margin = new Thickness(18, 0, 0, 0) };
        right.Children.Add(new TextBlock { Text = "Top-Apps · RAM", FontWeight = FontWeights.SemiBold, FontSize = 13 });
        foreach (var app in _services.Status.TopApps(5))
        {
            var line = new Grid { Margin = new Thickness(0, 5, 0, 0) };
            line.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            line.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            line.Children.Add(new TextBlock { Text = app.Name, FontSize = 11.5, TextTrimming = TextTrimming.CharacterEllipsis });
            var value = new TextBlock
            {
                Text = $"{app.MemoryMb:0} MB",
                FontSize = 11,
                Foreground = Ui.Brush("MutedBrush"),
            };
            Grid.SetColumn(value, 1);
            line.Children.Add(value);
            right.Children.Add(line);

            var bar = new ProgressBar
            {
                Minimum = 0,
                Maximum = Math.Max(1, memory.TotalGb * 1024),
                Value = app.MemoryMb,
                Height = 3,
                Margin = new Thickness(0, 3, 0, 0),
                Foreground = Ui.Brush("AccentBrush"),
                Background = Ui.Brush("SurfaceAltBrush"),
            };
            right.Children.Add(bar);
        }

        right.Children.Add(new TextBlock
        {
            Text = "Internet-Geschwindigkeit",
            FontWeight = FontWeights.SemiBold,
            FontSize = 13,
            Margin = new Thickness(0, 14, 0, 4),
        });
        right.Children.Add(Ui.Muted("Test auf Knopfdruck – in dieser Etappe noch nicht angeschlossen."));

        Grid.SetColumn(right, 1);
        grid.Children.Add(right);
        return grid;
    }

    private static Grid Ring(double percent, string center, string label, string line1, string line2)
    {
        var size = 104.0;
        var grid = new Grid { Width = size, Height = size };

        grid.Children.Add(new Ellipse
        {
            Stroke = Ui.Brush("SurfaceAltBrush"),
            StrokeThickness = 8,
            Margin = new Thickness(4),
        });

        var clamped = Math.Clamp(percent, 0, 100);
        if (clamped > 0.5)
        {
            var radius = (size - 8) / 2;
            var angle = clamped / 100 * 360;
            var start = new Point(size / 2, 4);
            var radians = (angle - 90) * Math.PI / 180;
            var end = new Point(
                size / 2 + radius * Math.Cos(radians),
                4 + radius + radius * Math.Sin(radians));

            var figure = new PathFigure { StartPoint = start, IsClosed = false };
            figure.Segments.Add(new ArcSegment
            {
                Point = end,
                Size = new Size(radius, radius),
                IsLargeArc = angle > 180,
                SweepDirection = SweepDirection.Clockwise,
            });

            var geometry = new PathGeometry();
            geometry.Figures.Add(figure);
            grid.Children.Add(new PathShape
            {
                Data = geometry,
                Stroke = Ui.Brush("AccentBrush"),
                StrokeThickness = 8,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round,
            });
        }

        var texts = new StackPanel { VerticalAlignment = VAlign.Center, HorizontalAlignment = HAlign.Center };
        texts.Children.Add(new TextBlock
        {
            Text = center,
            FontSize = 19,
            FontWeight = FontWeights.SemiBold,
            HorizontalAlignment = HAlign.Center,
        });
        texts.Children.Add(new TextBlock
        {
            Text = label,
            FontSize = 9.5,
            Foreground = Ui.Brush("MutedBrush"),
            HorizontalAlignment = HAlign.Center,
        });
        texts.Children.Add(new TextBlock
        {
            Text = line1,
            FontSize = 8.5,
            Foreground = Ui.Brush("MutedBrush"),
            HorizontalAlignment = HAlign.Center,
            Margin = new Thickness(0, 3, 0, 0),
        });
        texts.Children.Add(new TextBlock
        {
            Text = line2,
            FontSize = 8.5,
            Foreground = Ui.Brush("MutedBrush"),
            HorizontalAlignment = HAlign.Center,
        });
        grid.Children.Add(texts);
        return grid;
    }

    // ================= Zwischenablage =================
    private UIElement BuildClipboard()
    {
        var panel = new StackPanel();

        if (!_services.Clipboard.Enabled)
        {
            panel.Children.Add(Ui.Muted("Der Verlauf ist aus. Er wird nur lokal gespeichert und nie gesendet."));
            var enable = Ui.Button("Verlauf aktivieren", "PrimaryButton", (_, _) =>
            {
                _services.Config.ClipboardHistoryEnabled = true;
                _services.Clipboard.Enable();
                _services.SaveConfig();
                Select(3);
            });
            enable.Margin = new Thickness(0, 12, 0, 0);
            panel.Children.Add(enable);
            return panel;
        }

        var search = Ui.Input();
        search.FontSize = 12;
        var list = new StackPanel { Margin = new Thickness(0, 10, 0, 0) };

        void Fill(string filter)
        {
            list.Children.Clear();
            var entries = _services.Clipboard.Entries
                .Where(e => filter.Length == 0
                            || e.Title.Contains(filter, StringComparison.OrdinalIgnoreCase)
                            || e.Text.Contains(filter, StringComparison.OrdinalIgnoreCase))
                .Take(40)
                .ToList();

            if (entries.Count == 0)
            {
                list.Children.Add(Ui.Muted("Noch nichts kopiert."));
                return;
            }

            foreach (var entry in entries)
            {
                var row = new Border
                {
                    Background = Ui.Brush("SurfaceAltBrush"),
                    CornerRadius = new CornerRadius(10),
                    Padding = new Thickness(10),
                    Margin = new Thickness(0, 0, 0, 4),
                    Child = new Grid
                    {
                        Children =
                        {
                            new TextBlock
                            {
                                Text = entry.Title,
                                FontSize = 11.5,
                                TextTrimming = TextTrimming.CharacterEllipsis,
                                MaxWidth = 420,
                            },
                            new TextBlock
                            {
                                Text = entry.Time.ToString("HH:mm"),
                                FontSize = 10,
                                Foreground = Ui.Brush("MutedBrush"),
                                HorizontalAlignment = HAlign.Right,
                            },
                        },
                    },
                };
                list.Children.Add(row);
            }
        }

        search.TextChanged += (_, _) => Fill(search.Text.Trim());
        Fill("");

        panel.Children.Add(search);
        panel.Children.Add(new TextBlock
        {
            Text = $"{_services.Clipboard.Entries.Count} Einträge",
            Style = Ui.Style("Muted"),
            Margin = new Thickness(0, 6, 0, 0),
        });
        panel.Children.Add(list);

        var clear = Ui.Button("Verlauf löschen", "DangerButton", (_, _) =>
        {
            _services.Clipboard.Clear();
            Select(3);
        }, 12);
        clear.Margin = new Thickness(0, 8, 0, 0);
        panel.Children.Add(clear);
        return panel;
    }

    // ================= Apps =================
    private UIElement BuildApps()
    {
        var grid = new WrapPanel();
        foreach (var (label, glyph, target) in new[]
                 {
                     ("Explorer", "\uE8B7", "explorer.exe"),
                     ("Einstellungen", "\uE713", "ms-settings:"),
                     ("Task-Manager", "\uE9D9", "taskmgr.exe"),
                     ("Editor", "\uE70F", "notepad.exe"),
                     ("Rechner", "\uE8EF", "calc.exe"),
                     ("Terminal", "\uE756", "wt.exe"),
                 })
        {
            var tile = new Border
            {
                Width = 150,
                Height = 74,
                Background = Ui.Brush("SurfaceAltBrush"),
                CornerRadius = new CornerRadius(14),
                Padding = new Thickness(12),
                Margin = new Thickness(0, 0, 8, 8),
                Cursor = Cursors.Hand,
                Child = new StackPanel
                {
                    Children =
                    {
                        Ui.Icon(glyph, 18, Ui.Brush("AccentBrush")),
                        new TextBlock { Text = label, FontSize = 11.5, Margin = new Thickness(0, 6, 0, 0) },
                    },
                },
            };
            tile.MouseLeftButtonUp += (_, _) => Open(target);
            grid.Children.Add(tile);
        }

        var panel = new StackPanel();
        panel.Children.Add(Ui.Muted("Angeheftete Apps starten. Rechtsklick zum Anheften folgt in einer späteren Etappe."));
        panel.Children.Add(grid);
        return panel;
    }

    // ================= Wallpaper =================
    private UIElement BuildWallpaper()
    {
        var panel = new StackPanel();
        panel.Children.Add(Ui.Muted($"Zuletzt · {_services.Config.Items.Count} Bilder"));

        var strip = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 10, 0, 0) };
        foreach (var item in _services.Config.Items.Take(8))
        {
            var thumb = _services.ThumbPath(item.Id);
            var preview = new Border
            {
                Width = 190,
                Height = 116,
                CornerRadius = new CornerRadius(14),
                Background = Ui.Brush("SurfaceAltBrush"),
                Margin = new Thickness(0, 0, 10, 0),
                ClipToBounds = true,
            };

            if (File.Exists(thumb))
            {
                try
                {
                    var bitmap = new System.Windows.Media.Imaging.BitmapImage();
                    bitmap.BeginInit();
                    bitmap.CacheOption = System.Windows.Media.Imaging.BitmapCacheOption.OnLoad;
                    bitmap.UriSource = new Uri(thumb);
                    bitmap.EndInit();
                    preview.Child = new Image { Source = bitmap, Stretch = Stretch.UniformToFill };
                }
                catch (Exception)
                {
                }
            }

            if (preview.Child is null)
            {
                preview.Child = Ui.Icon("\uE714", 24, Ui.Brush("AccentSoftBrush"));
            }

            var caption = new TextBlock
            {
                Text = item.Title,
                FontSize = 10.5,
                TextTrimming = TextTrimming.CharacterEllipsis,
                Foreground = Ui.Brush("MutedBrush"),
                Margin = new Thickness(0, 5, 0, 0),
            };

            var card = new StackPanel { Margin = new Thickness(0, 0, 0, 0) };
            card.Children.Add(preview);
            card.Children.Add(caption);
            var holder = new Border
            {
                Padding = new Thickness(2),
                Cursor = Cursors.Hand,
                Child = card,
                Margin = new Thickness(0, 0, 12, 0),
            };
            holder.MouseLeftButtonUp += (_, _) =>
            {
                _ = _services.ApplyWallpaperAsync(item.Id);
                StatusLine.Text = "Wallpaper angewendet.";
            };
            strip.Children.Add(holder);
        }

        if (strip.Children.Count == 0)
        {
            strip.Children.Add(Ui.Muted("Die Bibliothek ist leer."));
        }

        panel.Children.Add(new ScrollViewer
        {
            Content = strip,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Disabled,
        });
        return panel;
    }

    // ================= Energie =================
    private UIElement BuildPower()
    {
        var grid = new UniformGrid { Columns = 4, Margin = new Thickness(0, 16, 0, 0) };

        grid.Children.Add(PowerButton("\uE72E", "Sperren", () => NativePower.Lock()));
        grid.Children.Add(PowerButton("\uE708", "Ruhezustand", () =>
        {
            if (Confirm("Ruhezustand?"))
            {
                System.Windows.Forms.Application.SetSuspendState(
                    System.Windows.Forms.PowerState.Suspend, false, false);
            }
        }));
        grid.Children.Add(PowerButton("\uE777", "Neustart", () =>
        {
            if (Confirm("PC neu starten?"))
            {
                NativePower.Run("shutdown", "/r /t 0");
            }
        }));
        grid.Children.Add(PowerButton("\uE7E8", "Herunterfahren", () =>
        {
            if (Confirm("PC herunterfahren?"))
            {
                NativePower.Run("shutdown", "/s /t 0");
            }
        }));

        var panel = new StackPanel();
        panel.Children.Add(Ui.Muted("Neustart und Herunterfahren fragen vorher nach."));
        panel.Children.Add(grid);
        return panel;
    }

    private static bool Confirm(string question)
        => MessageBox.Show(question, "Wallura", MessageBoxButton.YesNo, MessageBoxImage.Question)
           == MessageBoxResult.Yes;

    private Border PowerButton(string glyph, string label, Action action)
    {
        var border = new Border
        {
            Background = Ui.Brush("SurfaceAltBrush"),
            CornerRadius = new CornerRadius(16),
            Padding = new Thickness(10),
            Margin = new Thickness(0, 0, 8, 0),
            Cursor = Cursors.Hand,
            Child = new StackPanel
            {
                Children =
                {
                    Ui.Icon(glyph, 20, Ui.Brush("AccentSoftBrush")),
                    new TextBlock { Text = label, FontSize = 11, Margin = new Thickness(0, 8, 0, 0) },
                },
            },
        };
        border.MouseLeftButtonUp += (_, _) => action();
        return border;
    }

    // ================= Hilfe =================
    private static bool IsDarkMode()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
            return key?.GetValue("AppsUseLightTheme") is int value && value == 0;
        }
        catch (Exception)
        {
            return true;
        }
    }

    private void ToggleDarkMode()
    {
        try
        {
            var dark = !IsDarkMode();
            using var key = Registry.CurrentUser.OpenSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", writable: true);
            key?.SetValue("AppsUseLightTheme", dark ? 0 : 1, RegistryValueKind.DWord);
            key?.SetValue("SystemUsesLightTheme", dark ? 0 : 1, RegistryValueKind.DWord);
            SendMessageTimeout(new IntPtr(0xffff), 0x001A, IntPtr.Zero, IntPtr.Zero, 0, 1000, out _);
            StatusLine.Text = dark ? "Dunkelmodus an." : "Dunkelmodus aus.";
            Select(0);
        }
        catch (Exception ex)
        {
            _services.Log("Dunkelmodus", ex);
            StatusLine.Text = "Dunkelmodus konnte nicht geändert werden.";
        }
    }

    private void Open(string target)
    {
        try
        {
            Process.Start(new ProcessStartInfo(target) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            _services.Log("Öffnen " + target, ex);
            StatusLine.Text = "Konnte nicht geöffnet werden.";
        }
    }

    [DllImport("user32.dll")]
    private static extern IntPtr SendMessageTimeout(
        IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
}

internal static class NativePower
{
    [DllImport("user32.dll")]
    private static extern bool LockWorkStation();

    public static void Lock() => LockWorkStation();

    public static void Run(string file, string arguments)
    {
        try
        {
            Process.Start(new ProcessStartInfo(file, arguments) { CreateNoWindow = true, UseShellExecute = false });
        }
        catch (Exception)
        {
        }
    }
}
