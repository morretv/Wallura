using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using Wallura.App.Services;

namespace Wallura.App.Views;

public sealed class InfoView : UserControl
{
    public InfoView(AppServices services)
    {
        var panel = new StackPanel { MaxWidth = 760, HorizontalAlignment = HAlign.Left };
        panel.Children.Add(Ui.H1($"Wallura {AppServices.Version}"));
        panel.Children.Add(Ui.Body("Wallpaper hinter den Desktop-Symbolen, mit Leisten, Notch, Widgets und Kontroll-Panel."));

        var about = new StackPanel();
        about.Children.Add(Ui.H2("Über diese Fassung"));
        about.Children.Add(Ui.Muted("Neu in 3.0: C#/.NET statt Python, überlappungsfreies Layout, Glas-Design, Kontroll-Panel, Widgets und Handy-Dashboard."));
        about.Children.Add(Ui.Separator());
        about.Children.Add(Ui.Row("Wallpaper-Engine", services.Wallpaper.IsRunning ? "mpv läuft" : "mpv bereit",
            new TextBlock { Text = "", Width = 1 }));
        about.Children.Add(Ui.Row("Datenordner", "%APPDATA%\\Wallura",
            Ui.Button("Öffnen", "GhostButton", (_, _) => Open(services.DataDirectory))));
        about.Children.Add(Ui.Row("Fehlerprotokoll", "error.log",
            Ui.Button("Öffnen", "GhostButton", (_, _) =>
            {
                if (File.Exists(services.ErrorLogPath))
                {
                    Open(services.ErrorLogPath);
                }
                else
                {
                    MessageBox.Show("Es gibt noch kein Fehlerprotokoll.", "Wallura");
                }
            })));
        panel.Children.Add(WithSpacing(Ui.Card(about)));

        var update = new StackPanel();
        update.Children.Add(Ui.H2("Updates"));
        update.Children.Add(Ui.Muted($"Aktuelle Version: v{AppServices.Version}. Updates kommen als Wallura-Setup.exe von GitHub."));
        var check = Ui.Button("Jetzt nach Updates suchen", "PrimaryButton", async (_, _) =>
        {
            await services.CheckUpdatesAsync(manual: true);
        });
        check.Margin = new Thickness(0, 10, 0, 0);
        update.Children.Add(check);
        panel.Children.Add(WithSpacing(Ui.Card(update)));

        var shortcuts = new StackPanel();
        shortcuts.Children.Add(Ui.H2("Tastenkürzel"));
        shortcuts.Children.Add(Ui.Muted("Leertaste: Pause · N: nächstes Wallpaper · R: zufälliges Wallpaper · F: Favorit · Esc: Kontroll-Panel schließen · Strg+V: einfügen"));
        panel.Children.Add(WithSpacing(Ui.Card(shortcuts)));

        Content = new ScrollViewer
        {
            Content = panel,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
        };
    }

    private static StackPanel WithSpacing(Border card)
    {
        card.Margin = new Thickness(0, 0, 0, 14);
        var wrapper = new StackPanel();
        wrapper.Children.Add(card);
        return wrapper;
    }

    private static void Open(string target)
    {
        try
        {
            Process.Start(new ProcessStartInfo(target) { UseShellExecute = true });
        }
        catch (Exception)
        {
        }
    }
}
