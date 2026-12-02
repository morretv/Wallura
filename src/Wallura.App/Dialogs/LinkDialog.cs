using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using Wallura.App.Views;

namespace Wallura.App.Dialogs;

public enum LinkKind
{
    Video,
    Image,
}

/// <summary>
/// Link einfügen oder tippen. Der Fehler der Python-Fassung (kein Einfügen-Knopf,
/// Knopfzeile lief aus dem Fenster) ist hier behoben: Einfügen hat einen eigenen
/// Knopf, Strg+V und ein Rechtsklick-Menü, die Knopfzeile bricht um, und das
/// Fenster bleibt vollständig auf dem Bildschirm.
/// </summary>
public sealed class LinkDialog : Window
{
    private readonly TextBox _input;
    private readonly TextBlock _error;

    public LinkDialog(LinkKind kind = LinkKind.Video)
    {
        Title = kind == LinkKind.Video ? "Wallpaper über Link" : "Bild über Link";
        Width = 560;
        MinWidth = 420;
        MinHeight = 240;
        SizeToContent = SizeToContent.Height;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        ResizeMode = ResizeMode.CanResize;
        Background = (Brush)Application.Current.FindResource("BgBrush");
        Foreground = (Brush)Application.Current.FindResource("TextBrush");
        WindowStyle = WindowStyle.SingleBorderWindow;

        var panel = new StackPanel { Margin = new Thickness(24) };

        panel.Children.Add(new TextBlock
        {
            Text = kind == LinkKind.Video ? "Videolink" : "Bildlink",
            Style = Ui.Style("H1"),
            FontSize = 22,
        });
        panel.Children.Add(new TextBlock
        {
            Text = kind == LinkKind.Video
                ? "YouTube, Vimeo oder eine direkte Adresse zu einer Videodatei."
                : "Direkte Adresse zu einem Bild (JPG, PNG, WebP).",
            Style = Ui.Style("Muted"),
            Margin = new Thickness(0, 2, 0, 14),
            TextWrapping = TextWrapping.Wrap,
        });

        _input = Ui.Input();
        _input.FontSize = 14;
        _input.MinHeight = 42;
        _input.KeyDown += Input_KeyDown;

        var menu = new ContextMenu();
        var pasteItem = new MenuItem { Header = "Einfügen" };
        pasteItem.Click += (_, _) => Paste();
        menu.Items.Add(pasteItem);
        menu.Items.Add(new Separator());
        var cut = new MenuItem { Header = "Ausschneiden" };
        cut.Click += (_, _) => _input.Cut();
        menu.Items.Add(cut);
        var copy = new MenuItem { Header = "Kopieren" };
        copy.Click += (_, _) => _input.Copy();
        menu.Items.Add(copy);
        _input.ContextMenu = menu;

        panel.Children.Add(_input);

        _error = new TextBlock
        {
            Text = "",
            Foreground = (Brush)Application.Current.FindResource("DangerBrush"),
            FontSize = 12.5,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 8, 0, 0),
        };
        panel.Children.Add(_error);

        var buttons = new WrapPanel { Margin = new Thickness(0, 16, 0, 0) };
        var pasteButton = Ui.Button("Einfügen", "GhostButton", (_, _) => Paste());
        pasteButton.MinWidth = 108;
        buttons.Children.Add(pasteButton);

        var add = Ui.Button("Hinzufügen", "PrimaryButton", (_, _) => Accept());
        add.MinWidth = 128;
        add.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(add);

        var cancel = Ui.Button("Abbrechen", "GhostButton", (_, _) => DialogResult = false);
        cancel.MinWidth = 108;
        cancel.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(cancel);

        panel.Children.Add(buttons);
        Content = panel;

        Loaded += (_, _) =>
        {
            _input.Focus();
            Keyboard.Focus(_input);
        };
    }

    public string Link { get; private set; } = "";

    private void Input_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Enter)
        {
            Accept();
            e.Handled = true;
        }
        else if (e.Key == Key.Escape)
        {
            DialogResult = false;
            e.Handled = true;
        }
    }

    /// <summary>Zwischenablage mit Wiederholung lesen – sie kann kurz gesperrt sein.</summary>
    private void Paste()
    {
        for (var attempt = 0; attempt < 10; attempt++)
        {
            try
            {
                if (!Clipboard.ContainsText())
                {
                    _error.Text = "Die Zwischenablage enthält keinen Text.";
                    return;
                }

                var text = Clipboard.GetText(TextDataFormat.UnicodeText);
                if (string.IsNullOrWhiteSpace(text))
                {
                    _error.Text = "Die Zwischenablage ist leer.";
                    return;
                }

                var normalized = Normalize(text);
                _input.Text = _input.Text.Length > 0 && !_input.Text.EndsWith(' ')
                    ? _input.Text + " " + normalized
                    : _input.Text + normalized;
                _input.CaretIndex = _input.Text.Length;
                _error.Text = "";
                return;
            }
            catch (COMException)
            {
                Thread.Sleep(60);
            }
            catch (Exception)
            {
                _error.Text = "Die Zwischenablage konnte nicht gelesen werden.";
                return;
            }
        }

        _error.Text = "Die Zwischenablage ist gerade gesperrt. Bitte erneut versuchen.";
    }

    /// <summary>Leerzeichen, Zeilenumbrüche und unsichtbare Zeichen entfernen, Schema ergänzen.</summary>
    public static string Normalize(string value)
    {
        var builder = new System.Text.StringBuilder(value.Length);
        foreach (var ch in value.Trim().Trim('"', '\'', '<', '>'))
        {
            if (char.IsWhiteSpace(ch) || ch == '\u200B' || ch == '\uFEFF')
            {
                continue;
            }

            builder.Append(ch);
        }

        var text = builder.ToString();
        if (text.Length == 0)
        {
            return "";
        }

        if (!text.Contains("://", StringComparison.Ordinal))
        {
            text = "https://" + text;
        }

        return text;
    }

    private void Accept()
    {
        var normalized = Normalize(_input.Text);
        if (normalized.Length == 0)
        {
            _error.Text = "Bitte einen Link eingeben oder einfügen.";
            return;
        }

        if (!Uri.TryCreate(normalized, UriKind.Absolute, out var uri)
            || (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps)
            || uri.Host.Length == 0)
        {
            _error.Text = "Das ist kein gültiger Link. Beispiel: https://www.youtube.com/watch?v=…";
            return;
        }

        Link = uri.ToString();
        DialogResult = true;
    }
}
