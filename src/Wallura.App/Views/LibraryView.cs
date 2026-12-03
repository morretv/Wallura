using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;
using Wallura.App.Dialogs;
using Wallura.App.Services;
using Wallura.Core.Config;

namespace Wallura.App.Views;

public sealed class LibraryView : UserControl
{
    private readonly AppServices _services;
    private readonly WrapPanel _grid = new() { Margin = new Thickness(0, 6, 0, 0) };
    private readonly ComboBox _monitor;
    private readonly List<int?> _monitorTargets;

    public LibraryView(AppServices services)
    {
        _services = services;

        var root = new Grid();
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });

        var header = new Grid { Margin = new Thickness(0, 0, 0, 14) };
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        header.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var titles = new StackPanel();
        titles.Children.Add(Ui.H1("Wallpaper"));
        titles.Children.Add(Ui.Body("Eigene Videos und Links. Alles bleibt lokal in %APPDATA%\\Wallura."));
        header.Children.Add(titles);

        var actions = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VAlign.Center };
        var (monitorNames, monitorTargets) = MonitorChoices();
        _monitorTargets = monitorTargets;
        _monitor = Ui.Combo(monitorNames, monitorNames[0], _ => { }, 168);
        _monitor.Margin = new Thickness(0, 0, 8, 0);
        actions.Children.Add(_monitor);
        actions.Children.Add(Ui.Button("Datei hinzufügen", "GhostButton", (_, _) => AddFiles(), 12.5));
        var link = Ui.Button("Link hinzufügen", "PrimaryButton", (_, _) => AddLink(), 12.5);
        link.Margin = new Thickness(8, 0, 0, 0);
        actions.Children.Add(link);

        Grid.SetColumn(actions, 1);
        header.Children.Add(actions);
        root.Children.Add(header);

        _grid.ItemWidth = 272;
        var scroll = new ScrollViewer
        {
            Content = _grid,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
        };
        Grid.SetRow(scroll, 1);
        root.Children.Add(scroll);

        Content = root;

        services.Changed += Refresh;
        Refresh();
    }

    /// <summary>Namen und zugehörige Monitor-Indizes; die Liste ist nicht zwangsläufig 1:1 numeriert.</summary>
    private static (List<string> Names, List<int?> Targets) MonitorChoices()
    {
        var names = new List<string> { "Alle Monitore" };
        var targets = new List<int?> { null };
        try
        {
            var monitors = Interop.MonitorService.All();
            foreach (var monitor in monitors)
            {
                names.Add($"Monitor {monitor.Index + 1}");
                targets.Add(monitor.Index);
            }

            if (monitors.Count == 0)
            {
                names.Add("Monitor 1");
                targets.Add(0);
            }
        }
        catch (Exception)
        {
            names.Add("Monitor 1");
            targets.Add(0);
        }

        return (names, targets);
    }

    private int? SelectedMonitor()
        => _monitor.SelectedIndex >= 0 && _monitor.SelectedIndex < _monitorTargets.Count
            ? _monitorTargets[_monitor.SelectedIndex]
            : null;

    private void Refresh()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.Invoke(Refresh);
            return;
        }

        _grid.Children.Clear();

        if (_services.Config.Items.Count == 0)
        {
            var empty = new StackPanel { Margin = new Thickness(0, 40, 0, 0), HorizontalAlignment = HAlign.Center };
            empty.Children.Add(new TextBlock
            {
                Text = "\uE8FD",
                FontFamily = (FontFamily)Application.Current.FindResource("FontIcons"),
                FontSize = 42,
                Foreground = Ui.Brush("MutedBrush"),
                HorizontalAlignment = HAlign.Center,
            });
            empty.Children.Add(new TextBlock
            {
                Text = "Noch keine Wallpaper",
                Style = Ui.Style("H2"),
                HorizontalAlignment = HAlign.Center,
                Margin = new Thickness(0, 12, 0, 4),
            });
            empty.Children.Add(new TextBlock
            {
                Text = "Füge eine Videodatei hinzu oder einen Link (YouTube o. Ä.).",
                Style = Ui.Style("Muted"),
                HorizontalAlignment = HAlign.Center,
            });
            _grid.Children.Add(empty);
            return;
        }

        foreach (var item in _services.Config.Items)
        {
            _grid.Children.Add(Card(item));
        }
    }

    private UIElement Card(LibraryEntry item)
    {
        var stack = new StackPanel { Width = 236 };

        var preview = new Border
        {
            Height = 132,
            CornerRadius = new CornerRadius(12),
            ClipToBounds = true,
            Background = Placeholder(item.Id),
        };

        var thumb = _services.ThumbPath(item.Id);
        var content = new Grid();

        var imageShown = false;
        if (System.IO.File.Exists(thumb))
        {
            try
            {
                var bitmap = new BitmapImage();
                bitmap.BeginInit();
                bitmap.CacheOption = BitmapCacheOption.OnLoad;
                bitmap.UriSource = new Uri(thumb);
                bitmap.EndInit();
                content.Children.Add(new Image { Source = bitmap, Stretch = Stretch.UniformToFill });
                imageShown = true;
            }
            catch (Exception)
            {
            }
        }

        if (!imageShown)
        {
            content.Children.Add(new TextBlock
            {
                Text = item.Kind == "youtube" ? "\uE786" : "\uE714",
                FontFamily = (FontFamily)Application.Current.FindResource("FontIcons"),
                FontSize = 30,
                Foreground = Ui.Brush("AccentSoftBrush"),
                HorizontalAlignment = HAlign.Center,
                VerticalAlignment = VAlign.Center,
                Opacity = 0.75,
            });
        }

        var badges = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            HorizontalAlignment = HAlign.Right,
            VerticalAlignment = VAlign.Top,
            Margin = new Thickness(0, 8, 8, 0),
        };
        badges.Children.Add(Ui.Pill(item.Kind == "local" ? "Lokal" : item.Kind == "youtube" ? "YouTube" : "Web",
            Ui.Brush("GlassStrongBrush"), Ui.Brush("AccentSoftBrush")));
        content.Children.Add(badges);
        preview.Child = content;

        stack.Children.Add(preview);

        stack.Children.Add(new TextBlock
        {
            Text = item.Title,
            FontWeight = FontWeights.SemiBold,
            FontSize = 13.5,
            TextTrimming = TextTrimming.CharacterEllipsis,
            Margin = new Thickness(0, 10, 0, 2),
            Foreground = Ui.Brush("TextBrush"),
        });

        var assigned = _services.Config.Assign
            .Where(p => p.Value == item.Id)
            .Select(p => p.Key + 1)
            .OrderBy(i => i)
            .ToList();
        stack.Children.Add(Ui.Muted(assigned.Count == 0 ? "Nicht zugewiesen" : "Monitor " + string.Join(", ", assigned)));

        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 10, 0, 0) };
        buttons.Children.Add(Ui.Button("Anwenden", "PrimaryButton",
            (_, _) => _ = _services.ApplyWallpaperAsync(item.Id, SelectedMonitor()), 12));
        var fav = Ui.IconButton(_services.IsFavorite(item) ? "\uE735" : "\uE734",
            (_, _) =>
            {
                _services.SetFavorite(item.Id, !_services.IsFavorite(item));
                Refresh();
            }, "Favorit");
        fav.Margin = new Thickness(6, 0, 0, 0);
        buttons.Children.Add(fav);
        var remove = Ui.IconButton("\uE74D", (_, _) =>
        {
            if (MessageBox.Show($"„{item.Title}“ aus der Bibliothek entfernen?\nDie Datei selbst bleibt liegen.",
                    "Wallpaper entfernen", MessageBoxButton.YesNo, MessageBoxImage.Question) == MessageBoxResult.Yes)
            {
                _services.RemoveItem(item.Id);
            }
        }, "Entfernen");
        remove.Margin = new Thickness(4, 0, 0, 0);
        buttons.Children.Add(remove);
        stack.Children.Add(buttons);

        var card = Ui.Card(stack, 12);
        card.Margin = new Thickness(0, 0, 14, 14);
        return card;
    }

    private static Brush Placeholder(string id)
    {
        var hash = Math.Abs(id.GetHashCode());
        var a = Color.FromRgb((byte)(16 + hash % 30), (byte)(34 + hash % 40), (byte)(58 + hash % 50));
        var b = Color.FromRgb((byte)(30 + hash % 60), (byte)(96 + hash % 70), (byte)(130 + hash % 80));
        return new LinearGradientBrush(a, b, 45);
    }

    private async void AddFiles()
    {
        var dialog = new OpenFileDialog
        {
            Title = "Wallpaper hinzufügen",
            Filter = "Videos|*.mp4;*.webm;*.mkv;*.mov;*.avi;*.m4v|Alle Dateien|*.*",
            Multiselect = true,
        };

        if (dialog.ShowDialog() == true)
        {
            await _services.ImportFilesAsync(dialog.FileNames);
        }
    }

    private async void AddLink()
    {
        var dialog = new LinkDialog { Owner = Window.GetWindow(this) };
        if (dialog.ShowDialog() != true)
        {
            return;
        }

        var url = dialog.Link;
        _services.Say("Link wird geladen …");
        await _services.DownloadLinkAsync(url);
    }
}
