using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using Wallura.App.Views;

namespace Wallura.App.Dialogs;

public sealed class TextPrompt : Window
{
    private readonly TextBox _input;
    private readonly PasswordBox? _password;

    private TextPrompt(string title, string label, string initial, bool secret)
    {
        Title = title;
        Width = 420;
        SizeToContent = SizeToContent.Height;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        ResizeMode = ResizeMode.NoResize;
        Background = (Brush)Application.Current.FindResource("BgBrush");
        Foreground = (Brush)Application.Current.FindResource("TextBrush");

        var panel = new StackPanel { Margin = new Thickness(22) };
        panel.Children.Add(new TextBlock { Text = title, Style = Ui.Style("H2") });
        panel.Children.Add(new TextBlock
        {
            Text = label,
            Style = Ui.Style("Muted"),
            Margin = new Thickness(0, 2, 0, 12),
            TextWrapping = TextWrapping.Wrap,
        });

        if (secret)
        {
            _password = Ui.Password(double.NaN);
            panel.Children.Add(_password);
        }
        else
        {
            _input = Ui.Input(initial);
            panel.Children.Add(_input);
        }

        var buttons = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            HorizontalAlignment = HAlign.Right,
            Margin = new Thickness(0, 16, 0, 0),
        };
        buttons.Children.Add(Ui.Button("Abbrechen", "GhostButton", (_, _) => DialogResult = false));
        var ok = Ui.Button("Übernehmen", "PrimaryButton", (_, _) => Accept());
        ok.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(ok);
        panel.Children.Add(buttons);

        Content = panel;
        Loaded += (_, _) =>
        {
            if (_password is not null)
            {
                _password.Focus();
            }
            else
            {
                _input.Focus();
                _input.SelectAll();
            }
        };
    }

    public string Value { get; private set; } = "";

    public static string? Ask(Window? owner, string title, string label, string initial = "", bool secret = false)
    {
        var dialog = new TextPrompt(title, label, initial, secret) { Owner = owner };
        return dialog.ShowDialog() == true ? dialog.Value : null;
    }

    private void Accept()
    {
        Value = _password?.Password ?? _input.Text;
        if (!secretRequired() || Value.Length > 0)
        {
            DialogResult = true;
        }
    }

    private bool secretRequired() => _password is not null;
}
