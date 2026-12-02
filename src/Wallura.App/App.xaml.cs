using System.Drawing;
using System.Threading;
using System.Windows;
using System.Windows.Threading;
using Wallura.App.Interop;
using Wallura.App.Services;

namespace Wallura.App;

public partial class App : Application
{
    private Mutex? _mutex;
    private bool _ownsMutex;
    private System.Windows.Forms.NotifyIcon? _tray;
    private MainWindow? _window;
    private bool _minimized;

    public static AppServices Services { get; private set; } = null!;

    /// <summary>Notch, Leisten und Widgets; wird nach dem Hauptfenster erzeugt.</summary>
    public static Overlays.OverlayHost? Overlays { get; private set; }

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        _minimized = e.Args.Any(a => string.Equals(a, "--minimized", StringComparison.OrdinalIgnoreCase));

        // Alte Fassung kann beim Update noch kurz leben – deshalb mit Wartezeit.
        _mutex = new Mutex(initiallyOwned: true, @"Local\Wallura_SingleInstance", out var created);
        _ownsMutex = created;
        if (!created)
        {
            try
            {
                _ownsMutex = _mutex.WaitOne(TimeSpan.FromSeconds(4));
            }
            catch (AbandonedMutexException)
            {
                _ownsMutex = true;
            }

            if (!_ownsMutex)
            {
                Shutdown();
                return;
            }
        }

        DispatcherUnhandledException += OnDispatcherException;
        AppDomain.CurrentDomain.UnhandledException += (_, args) =>
        {
            if (args.ExceptionObject is Exception exception)
            {
                Services?.Log("Unbehandelt", exception);
            }
        };

        try
        {
            Services = AppServices.Create();
            Services.StartBackground();
            CreateTray();

            _window = new MainWindow(Services);
            MainWindow = _window;

            try
            {
                Overlays = new Overlays.OverlayHost(Services);
            }
            catch (Exception ex)
            {
                Services.Log("Overlays", ex);
            }

            if (_minimized)
            {
                _window.Hide();
            }
            else
            {
                _window.Show();
            }

            if (Services.Config.AutoUpdate)
            {
                _ = Services.CheckUpdatesAsync(manual: false);
            }

            if (Services.Admin.IsSignedIn)
            {
                _ = Services.RefreshAdminStateAsync();
            }
        }
        catch (Exception ex)
        {
            MessageBox.Show(
                "Wallura konnte nicht gestartet werden.\n\n" + ex.Message,
                "Wallura", MessageBoxButton.OK, MessageBoxImage.Error);
            Shutdown();
        }
    }

    private void CreateTray()
    {
        _tray = new System.Windows.Forms.NotifyIcon
        {
            Icon = SystemIcons.Application,
            Text = "Wallura",
            Visible = true,
        };

        var menu = new System.Windows.Forms.ContextMenuStrip();
        menu.Items.Add("Öffnen", null, (_, _) => ShowMainWindow());
        menu.Items.Add("Wallpaper neu starten", null, (_, _) => Services.RestartWallpaper());
        menu.Items.Add("Update suchen", null, (_, _) => _ = Services.CheckUpdatesAsync(manual: true));
        menu.Items.Add(new System.Windows.Forms.ToolStripSeparator());
        menu.Items.Add("Taskleiste wiederherstellen", null, (_, _) =>
        {
            new TaskbarController(Path.Combine(Services.DataDirectory, "taskbar_state.txt")).Restore();
        });
        menu.Items.Add("Beenden", null, (_, _) => ExitApp());

        _tray.ContextMenuStrip = menu;
        _tray.DoubleClick += (_, _) => ShowMainWindow();
    }

    public void ShowMainWindow()
    {
        if (_window is null)
        {
            return;
        }

        _window.Show();
        _window.WindowState = WindowState.Normal;
        _window.Activate();
    }

    public void ExitApp()
    {
        _tray?.Dispose();
        _tray = null;
        Overlays?.Dispose();
        Services?.Shutdown();
        Shutdown();
    }

    private void OnDispatcherException(object sender, DispatcherUnhandledExceptionEventArgs e)
    {
        Services?.Log("Oberfläche", e.Exception);
        e.Handled = true;
        MessageBox.Show(
            "Es ist ein Fehler aufgetreten. Einzelheiten stehen in error.log.\n\n" + e.Exception.Message,
            "Wallura", MessageBoxButton.OK, MessageBoxImage.Warning);
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _tray?.Dispose();

        if (_ownsMutex)
        {
            try
            {
                _mutex?.ReleaseMutex();
            }
            catch (ApplicationException)
            {
            }
        }

        _mutex?.Dispose();
        base.OnExit(e);
    }
}
