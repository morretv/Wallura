using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using Wallura.App.Interop;
using Wallura.App.Services;
using Wallura.App.Views;

namespace Wallura.App;

public partial class MainWindow : Window
{
    private readonly AppServices _services;
    private readonly Dictionary<string, UserControl> _pages = new();
    private bool _closeHintShown;

    public MainWindow(AppServices services)
    {
        _services = services;
        InitializeComponent();

        FitToWorkArea();

        VersionChip.Text = "v" + AppServices.Version;
        StatusText.Text = "Bereit.";
        MpvState.Text = $"mpv: {(services.Wallpaper.IsRunning ? "läuft" : "bereit")}";

        services.StatusMessage += OnStatusMessage;
        services.Changed += OnChanged;

        Loaded += (_, _) =>
        {
            ApplyGlass();
            NavLibrary.IsChecked = true;
            RefreshAdminUi();
            RefreshLibraryCount();
        };

        Closing += OnClosing;
        SourceInitialized += (_, _) => ApplyGlass();
        PreviewKeyDown += OnPreviewKeyDown;
    }

    /// <summary>Kleine Bildschirme: das Fenster darf nicht größer als der Arbeitsbereich sein.</summary>
    private void FitToWorkArea()
    {
        var area = SystemParameters.WorkArea;
        var width = Math.Min(Width, area.Width - 24);
        var height = Math.Min(Height, area.Height - 24);
        if (width <= 0)
        {
            width = area.Width;
        }

        if (height <= 0)
        {
            height = area.Height;
        }

        MinWidth = Math.Min(MinWidth, width);
        MinHeight = Math.Min(MinHeight, height);
        Width = width;
        Height = height;
    }

    /// <summary>Leertaste, N, R und F – dieselben Kürzel wie in der Python-Fassung.</summary>
    private void OnPreviewKeyDown(object sender, KeyEventArgs e)
    {
        if (Keyboard.Modifiers != ModifierKeys.None)
        {
            return;
        }

        // In Eingabefeldern und offenen Listen haben die Tasten ihre normale Bedeutung.
        if (Keyboard.FocusedElement is System.Windows.Controls.Primitives.TextBoxBase
            or PasswordBox or ComboBox or ComboBoxItem)
        {
            return;
        }

        switch (e.Key)
        {
            case Key.Space:
                _services.TogglePause();
                e.Handled = true;
                break;
            case Key.N:
                _services.NextWallpaper();
                e.Handled = true;
                break;
            case Key.R:
                _services.RandomWallpaper();
                e.Handled = true;
                break;
            case Key.F:
                _services.ToggleFavoriteCurrent();
                e.Handled = true;
                break;
        }
    }

    private void ApplyGlass()
    {
        try
        {
            var helper = new WindowInteropHelper(this);
            WindowEffects.Apply(helper.Handle, _services.Config.Appearance != "Einfach");
        }
        catch (Exception ex)
        {
            _services.Log("Glas", ex);
        }
    }

    private void OnClosing(object? sender, System.ComponentModel.CancelEventArgs e)
    {
        // Schließen legt Wallura in den Infobereich, statt es zu beenden.
        e.Cancel = true;
        Hide();

        if (!_closeHintShown)
        {
            _closeHintShown = true;
            _services.Say("Wallura läuft im Infobereich weiter. Beenden über das Symbol dort.");
        }
    }

    private void OnStatusMessage(string message)
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.Invoke(() => OnStatusMessage(message));
            return;
        }

        StatusText.Text = message;
        MpvState.Text = $"mpv: {(_services.Wallpaper.IsRunning ? "läuft" : "bereit")}";
    }

    private void OnChanged()
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.Invoke(OnChanged);
            return;
        }

        RefreshAdminUi();
        RefreshLibraryCount();
        RefreshUpdateBanner();
    }

    private void RefreshAdminUi()
    {
        NavAdmin.Visibility = _services.IsAdmin ? Visibility.Visible : Visibility.Collapsed;
        AdminStateText.Text = _services.IsAdmin ? "Administrator: MorreTv" : "Kein Administrator";
        if (!_services.IsAdmin && NavAdmin.IsChecked == true)
        {
            NavLibrary.IsChecked = true;
        }
    }

    private void RefreshLibraryCount()
    {
        var count = _services.Config.Items.Count;
        LibraryCount.Text = count == 1 ? "1 Video" : $"{count} Videos";
    }

    private void RefreshUpdateBanner()
    {
        if (_services.PendingUpdate is { } info)
        {
            UpdateBanner.Visibility = Visibility.Visible;
            UpdateText.Text = $"Update v{info.Version} ist verfügbar.";
        }
        else
        {
            UpdateBanner.Visibility = Visibility.Collapsed;
        }
    }

    private void Nav_Checked(object sender, RoutedEventArgs e)
    {
        if (sender is not RadioButton { Tag: string tag })
        {
            return;
        }

        if (!_pages.TryGetValue(tag, out var page))
        {
            page = tag switch
            {
                "library" => new LibraryView(_services),
                "settings" => new SettingsView(_services),
                "account" => new AccountView(_services),
                "admin" => new AdminView(_services),
                _ => new InfoView(_services),
            };
            _pages[tag] = page;
        }

        PageHost.Content = page;
    }

    // ---- Fensterknöpfe ---------------------------------------------------
    private void TitleBar_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (e.ClickCount == 2)
        {
            ToggleMaximize();
            return;
        }

        if (e.LeftButton == MouseButtonState.Pressed)
        {
            DragMove();
        }
    }

    private void Minimize_Click(object sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;

    private void Maximize_Click(object sender, RoutedEventArgs e) => ToggleMaximize();

    private void ToggleMaximize()
        => WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;

    private void Close_Click(object sender, RoutedEventArgs e) => Hide();

    private async void InstallUpdate_Click(object sender, RoutedEventArgs e)
    {
        var path = await _services.DownloadUpdateAsync();
        if (path is not null)
        {
            _services.InstallUpdate(path);
        }
        else
        {
            _services.Say("Update konnte nicht geladen werden.");
        }
    }

    private void HideUpdate_Click(object sender, RoutedEventArgs e) => UpdateBanner.Visibility = Visibility.Collapsed;
}
