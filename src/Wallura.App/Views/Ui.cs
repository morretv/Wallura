using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Wallura.App.Views;

/// <summary>Baut Oberflächen aus den Tokens in Theme.xaml, damit alles gleich aussieht.</summary>
internal static class Ui
{
    public static Style Style(string key) => (Style)Application.Current.FindResource(key);

    public static Brush Brush(string key) => (Brush)Application.Current.FindResource(key);

    public static TextBlock H1(string text) => new()
    {
        Text = text,
        Style = Style("H1"),
        Margin = new Thickness(0, 0, 0, 4),
    };

    public static TextBlock H2(string text) => new()
    {
        Text = text,
        Style = Style("H2"),
        Margin = new Thickness(0, 0, 0, 8),
    };

    public static TextBlock Body(string text) => new()
    {
        Text = text,
        Style = Style("Muted"),
        Margin = new Thickness(0, 0, 0, 0),
    };

    public static TextBlock Muted(string text) => new()
    {
        Text = text,
        Style = Style("Muted"),
    };

    public static TextBlock Icon(string glyph, double size = 18, Brush? brush = null)
    {
        var block = new TextBlock
        {
            Text = glyph,
            Style = Style("Icon"),
            FontSize = size,
        };
        if (brush is not null)
        {
            block.Foreground = brush;
        }

        return block;
    }

    public static Border Card(UIElement child, double padding = 20, bool glass = false)
    {
        var border = new Border
        {
            Style = Style(glass ? "GlassCard" : "Card"),
            Padding = new Thickness(padding),
            Child = child,
        };
        return border;
    }

    public static StackPanel Stack(double gap = 8, Orientation orientation = Orientation.Vertical)
        => new() { Orientation = orientation, Margin = new Thickness(0) };

    public static Button Button(string text, string styleKey, RoutedEventHandler? click = null, double fontSize = 13.5)
    {
        var button = new Button
        {
            Content = text,
            Style = Style(styleKey),
            FontSize = fontSize,
        };
        if (click is not null)
        {
            button.Click += click;
        }

        return button;
    }

    public static Button IconButton(string glyph, RoutedEventHandler? click = null, string tooltip = "")
    {
        var button = new Button
        {
            Content = glyph,
            Style = Style("IconButton"),
            ToolTip = tooltip,
        };
        if (click is not null)
        {
            button.Click += click;
        }

        return button;
    }

    /// <summary>Einstellungszeile: links Titel und Erklärung, rechts das Bedienelement.</summary>
    public static Grid Row(string title, string description, UIElement control)
    {
        var grid = new Grid { Margin = new Thickness(0, 6, 0, 6) };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var texts = new StackPanel { VerticalAlignment = VAlign.Center };
        texts.Children.Add(new TextBlock
        {
            Text = title,
            FontSize = 14,
            FontWeight = FontWeights.SemiBold,
            Foreground = Brush("TextBrush"),
        });
        if (!string.IsNullOrWhiteSpace(description))
        {
            texts.Children.Add(Muted(description));
        }

        Grid.SetColumn(texts, 0);
        grid.Children.Add(texts);

        if (control is FrameworkElement element)
        {
            element.VerticalAlignment = VAlign.Center;
            element.Margin = new Thickness(16, 0, 0, 0);
        }

        Grid.SetColumn(control, 1);
        grid.Children.Add(control);
        return grid;
    }

    public static CheckBox Toggle(string label, bool value, Action<bool> changed)
    {
        var box = new CheckBox
        {
            Content = label,
            IsChecked = value,
            Style = Style("Switch"),
            VerticalAlignment = VAlign.Center,
        };
        box.Checked += (_, _) => changed(true);
        box.Unchecked += (_, _) => changed(false);
        return box;
    }

    public static TextBox Input(string text = "", double width = double.NaN)
    {
        var box = new TextBox
        {
            Text = text,
            Style = Style("Input"),
            MinWidth = 160,
        };
        if (!double.IsNaN(width))
        {
            box.Width = width;
        }

        return box;
    }

    public static PasswordBox Password(double width = 220)
        => new()
        {
            Width = width,
            Padding = new Thickness(10, 8, 10, 8),
            Background = Brush("SurfaceAltBrush"),
            Foreground = Brush("TextBrush"),
            BorderBrush = Brush("BorderBrush"),
            CaretBrush = Brush("AccentBrush"),
        };

    public static ComboBox Combo(IEnumerable<string> items, string selected, Action<string>? changed = null, double width = 200)
    {
        var combo = new ComboBox
        {
            Width = width,
            Background = Brush("SurfaceAltBrush"),
            Foreground = Brush("TextBrush"),
            BorderBrush = Brush("BorderBrush"),
            Padding = new Thickness(8, 5, 8, 5),
        };
        foreach (var item in items)
        {
            combo.Items.Add(item);
        }

        combo.SelectedItem = selected;
        if (changed is not null)
        {
            combo.SelectionChanged += (_, _) =>
            {
                if (combo.SelectedItem is string value)
                {
                    changed(value);
                }
            };
        }

        return combo;
    }

    public static Slider Slider(int min, int max, int value, Action<int> changed, double width = 220)
    {
        var slider = new Slider
        {
            Minimum = min,
            Maximum = max,
            Value = value,
            Width = width,
            IsSnapToTickEnabled = true,
            TickFrequency = 1,
            VerticalAlignment = VAlign.Center,
        };
        slider.ValueChanged += (_, e) => changed((int)e.NewValue);
        return slider;
    }

    public static ScrollViewer Scroll(UIElement content, double gap = 18)
    {
        var panel = new StackPanel { Margin = new Thickness(0, 0, 6, 0) };
        if (content is Panel container)
        {
            container.Margin = new Thickness(0);
        }

        panel.Children.Add(content);
        return new ScrollViewer
        {
            Content = panel,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            Padding = new Thickness(0, 0, 10, gap),
            Focusable = false,
        };
    }

    public static Border Separator() => new()
    {
        Style = Style("Separator"),
    };

    public static Border Pill(string text, Brush background, Brush foreground)
    {
        return new Border
        {
            Background = background,
            CornerRadius = new CornerRadius(999),
            Padding = new Thickness(10, 4, 10, 4),
            Child = new TextBlock
            {
                Text = text,
                FontSize = 11.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = foreground,
            },
        };
    }
}
