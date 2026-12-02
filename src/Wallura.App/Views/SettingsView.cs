using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;
using QRCoder;
using Wallura.App.Services;
using Wallura.Core.Config;

namespace Wallura.App.Views;

public sealed class SettingsView : UserControl
{
    private readonly AppServices _services;
    private readonly StackPanel _root = new();
    private readonly DispatcherTimer _saveTimer;
    private Image? _qr;
    private TextBlock? _pairCode;
    private StackPanel? _deviceList;

    public SettingsView(AppServices services)
    {
        _services = services;

        _saveTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(600) };
        _saveTimer.Tick += (_, _) =>
        {
            _saveTimer.Stop();
            _services.SaveConfig();
            _services.NotifyChanged();
        };

        Content = new ScrollViewer
        {
            Content = _root,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Padding = new Thickness(0, 0, 12, 24),
        };

        Build();
    }

    private void SaveSoon()
    {
        _saveTimer.Stop();
        _saveTimer.Start();
    }

    private static StackPanel Section(string title, params UIElement[] children)
    {
        var panel = new StackPanel();
        panel.Children.Add(Ui.H2(title));
        foreach (var child in children)
        {
            panel.Children.Add(child);
        }

        var card = Ui.Card(panel, 20);
        card.Margin = new Thickness(0, 0, 0, 14);
        var wrapper = new StackPanel();
        wrapper.Children.Add(card);
        return wrapper;
    }

    private void Build()
    {
        _root.Children.Add(Ui.H1("Einstellungen"));
        _root.Children.Add(Ui.Body("Alles wird sofort gespeichert. Die Einstellungen liegen in config.json."));

        _root.Children.Add(Section("Darstellung",
            Ui.Row("Glas", "Mica/Acrylic auf Windows 11, Rückfall auf halbtransparente Flächen.",
                Ui.Combo(new[] { "Glas", "Einfach" }, _services.Config.Appearance, value =>
                {
                    _services.Config.Appearance = value;
                    SaveSoon();
                }, 150)),
            Ui.Row("Look", "Voreinstellung für Leiste, Farben und Symbole.",
                Ui.Combo(WalluraConfig.Looks, _services.Config.Look, value => _services.ApplyLook(value), 150)),
            Ui.Row("App-Symbol", "Farbe von Fenster- und Infobereichssymbol.",
                Ui.Combo(WalluraConfig.Icons, _services.Config.Icon, value =>
                {
                    _services.Config.Icon = value;
                    SaveSoon();
                }, 150)),
            Ui.Row("Mit Windows starten", "Startet Wallura minimiert im Infobereich.",
                Ui.Toggle("", AppServices.AutostartEnabled(), value =>
                {
                    AppServices.SetAutostart(value);
                    _services.Config.Autostart = value;
                    SaveSoon();
                }))));

        _root.Children.Add(Section("Wiedergabe",
            Ui.Row("Lautstärke", "0 % = stumm, ohne Tonspur.",
                Ui.Slider(0, 100, _services.Config.Volume, value =>
                {
                    _services.Config.Volume = value;
                    _services.Wallpaper.SetVolume(value);
                    SaveSoon();
                })),
            Ui.Row("Bildanpassung", "Füllen, einpassen oder strecken.",
                Ui.Combo(new[] { "cover", "contain", "stretch" }, _services.Config.Fit, value =>
                {
                    _services.Config.Fit = value;
                    _services.RestartWallpaper();
                    SaveSoon();
                }, 150)),
            Ui.Row("Qualität", "Maximale Höhe beim Herunterladen.",
                Ui.Combo(WalluraConfig.Qualities, _services.Config.Quality, value =>
                {
                    _services.Config.Quality = value;
                    SaveSoon();
                }, 120)),
            Ui.Row("Bei Vollbild pausieren", "Spiele und Vollbild-Apps bekommen die volle Leistung.",
                Ui.Toggle("", _services.Config.PauseFullscreen, value =>
                {
                    _services.Config.PauseFullscreen = value;
                    SaveSoon();
                })),
            Ui.Row("Automatischer Wechsel", "Wallpaper in festem Abstand wechseln.",
                Ui.Combo(new[] { "Aus", "5", "15", "30", "60", "180" },
                    _services.Config.RotateMin == 0 ? "Aus" : _services.Config.RotateMin.ToString(), value =>
                    {
                        _services.Config.RotateMin = value == "Aus" ? 0 : int.Parse(value);
                        SaveSoon();
                    }, 110))));

        _root.Children.Add(Section("Taskleiste, Notch und Widgets",
            Ui.Row("Eigene Taskleiste", "Ersetzt die Windows-Taskleiste, solange sie läuft.",
                Ui.Toggle("", Json.Bool(_services.Config.Bar, "on", false), value =>
                {
                    _services.Config.Bar["on"] = value;
                    _services.NotifyChanged();
                })),
            Ui.Row("Stil", "Blase, Leiste oder Kreis.",
                Ui.Combo(WalluraConfig.BarStyles, Json.Str(_services.Config.Bar, "style", "Blase"), value =>
                {
                    _services.Config.Bar["style"] = value;
                    SaveSoon();
                }, 130)),
            Ui.Row("Seitenleiste", "Taskleiste links oder rechts statt unten.",
                Ui.Combo(WalluraConfig.BarSides, Json.Str(_services.Config.Bar, "side", "Aus"), value =>
                {
                    _services.Config.Bar["side"] = value;
                    SaveSoon();
                }, 130)),
            Ui.Row("Windows-Taskleiste ausblenden", "Wird beim Beenden und nach einem Absturz wiederhergestellt.",
                Ui.Toggle("", Json.Bool(_services.Config.Bar, "taskbar", true), value =>
                {
                    _services.Config.Bar["taskbar"] = value;
                    SaveSoon();
                })),
            Ui.Row("Notch oben mittig", "Kleiner Auslöser für das Kontroll-Panel.",
                Ui.Toggle("", Json.Bool(_services.Config.Notch, "on", false), value =>
                {
                    _services.Config.Notch["on"] = value;
                    _services.NotifyChanged();
                })),
            Ui.Row("Musik-Widget", "Glas-Karte mit Titel und Tasten.",
                Ui.Toggle("", Json.Bool(_services.Config.Widgets, "music", false), value =>
                {
                    _services.Config.Widgets["music"] = value;
                    _services.NotifyChanged();
                })),
            Ui.Row("Akku-Widget", "Ladestand und Ladezustand.",
                Ui.Toggle("", Json.Bool(_services.Config.Widgets, "battery", false), value =>
                {
                    _services.Config.Widgets["battery"] = value;
                    _services.NotifyChanged();
                })),
            Ui.Row("Ping-Widget", "Latenz mit Farbcodierung.",
                Ui.Toggle("", Json.Bool(_services.Config.Widgets, "ping", false), value =>
                {
                    _services.Config.Widgets["ping"] = value;
                    _services.NotifyChanged();
                })),
            Ui.Row("Ping-Ziel", "Host:Port, Standard 1.1.1.1:443.",
                Ui.Input(Json.Str(_services.Config.Widgets, "ping_host", "1.1.1.1:443"), 170)),
            Ui.Row("Day-Clock", "Große Uhr mit Datum auf dem Desktop.",
                Ui.Toggle("", Json.Bool(_services.Config.Desk, "clock", true), value =>
                {
                    _services.Config.Desk["clock"] = value;
                    _services.NotifyChanged();
                }))));

        _root.Children.Add(Section("Updates",
            Ui.Row("Automatisch suchen", "Beim Start und alle 6 Stunden.",
                Ui.Toggle("", _services.Config.AutoUpdate, value =>
                {
                    _services.Config.AutoUpdate = value;
                    SaveSoon();
                })),
            Ui.Row("Quelle", "GitHub-Repo als name/repo. Leer = MorreTv/Wallura.",
                Ui.Input(_services.Config.UpdateRepo, 220)),
            BuildUpdateButtons()));

        _root.Children.Add(BuildPhoneSection());
        _root.Children.Add(BuildClipboardSection());
        _root.Children.Add(BuildSetupSection());
        _root.Children.Add(Section("Overlays",
            Ui.Row("Neu anordnen", "Berechnet Notch, Leisten und Widgets überlappungsfrei neu.",
                Ui.Button("Anordnen", "GhostButton", (_, _) =>
                {
                    _services.NotifyChanged();
                    _services.Say("Overlays neu angeordnet.");
                }))));
    }

    private UIElement BuildUpdateButtons()
    {
        var panel = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 8, 0, 0) };
        panel.Children.Add(Ui.Button("Jetzt suchen", "GhostButton", async (_, _) =>
        {
            await _services.CheckUpdatesAsync(manual: true);
        }));
        var install = Ui.Button("Herunterladen und installieren", "PrimaryButton", async (_, _) =>
        {
            var path = await _services.DownloadUpdateAsync();
            if (path is not null)
            {
                _services.InstallUpdate(path);
            }
        });
        install.Margin = new Thickness(8, 0, 0, 0);
        panel.Children.Add(install);
        return panel;
    }

    private UIElement BuildPhoneSection()
    {
        var panel = new StackPanel();
        panel.Children.Add(Ui.H2("Handy-Dashboard"));

        var status = Ui.Muted(_services.Config.PhoneEnabled
            ? $"Läuft auf Port {_services.Config.PhonePort}."
            : "Standardmäßig aus. Nur im lokalen Netzwerk erreichbar.");
        panel.Children.Add(status);

        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 10, 0, 0) };
        buttons.Children.Add(Ui.Button("Dashboard starten", "PrimaryButton", async (_, _) =>
        {
            var code = await _services.StartPhoneAsync();
            if (code is not null)
            {
                ShowPairing(code.Code);
            }
        }));
        var stop = Ui.Button("Beenden", "GhostButton", async (_, _) =>
        {
            await _services.StopPhoneAsync();
            _qr!.Source = null;
            _pairCode!.Text = "Dashboard ist aus.";
        });
        stop.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(stop);
        panel.Children.Add(buttons);

        _pairCode = new TextBlock
        {
            Text = _services.Config.PhoneEnabled ? "Kopplungscode erzeugen." : "Dashboard ist aus.",
            FontFamily = (FontFamily)Application.Current.FindResource("FontDisplay"),
            FontSize = 30,
            FontWeight = FontWeights.SemiBold,
            Foreground = Ui.Brush("AccentBrush"),
            Margin = new Thickness(0, 14, 0, 4),
        };
        panel.Children.Add(_pairCode);

        _qr = new Image { Width = 168, Height = 168, HorizontalAlignment = HAlign.Left };
        panel.Children.Add(_qr);

        panel.Children.Add(Ui.Muted("Am Handy die Adresse im Browser öffnen und den Code eingeben."));

        _deviceList = new StackPanel { Margin = new Thickness(0, 12, 0, 0) };
        panel.Children.Add(_deviceList);
        RefreshDevices();

        var card = Ui.Card(panel, 20);
        card.Margin = new Thickness(0, 0, 0, 14);
        var wrapper = new StackPanel();
        wrapper.Children.Add(card);
        return wrapper;
    }

    private void ShowPairing(string code)
    {
        if (_pairCode is null)
        {
            return;
        }

        var port = _services.Phone?.Port ?? _services.Config.PhonePort;
        _pairCode.Text = code;
        var address = $"http://{LocalAddress()}:{port}/";
        try
        {
            using var generator = new QRCodeGenerator();
            using var data = generator.CreateQrCode(address, QRCodeGenerator.ECCLevel.Q);
            var png = new PngByteQRCode(data).GetGraphic(8);
            var bitmap = new BitmapImage();
            bitmap.BeginInit();
            bitmap.CacheOption = BitmapCacheOption.OnLoad;
            bitmap.StreamSource = new MemoryStream(png);
            bitmap.EndInit();
            _qr!.Source = bitmap;
        }
        catch (Exception ex)
        {
            _services.Log("QR-Code", ex);
        }

        RefreshDevices();
        _services.Say($"Kopplungscode {code} – 5 Minuten gültig.");
    }

    private void RefreshDevices()
    {
        if (_deviceList is null)
        {
            return;
        }

        _deviceList.Children.Clear();
        var devices = _services.Phone?.Devices ?? Array.Empty<Wallura.Phone.PhoneDevice>();
        if (devices.Count == 0)
        {
            _deviceList.Children.Add(Ui.Muted("Noch kein Handy gekoppelt."));
            return;
        }

        foreach (var device in devices)
        {
            var row = new Grid { Margin = new Thickness(0, 4, 0, 4) };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.Children.Add(new TextBlock
            {
                Text = $"{device.Name} · zuletzt {device.LastSeen.ToLocalTime():dd.MM. HH:mm}",
                VerticalAlignment = VAlign.Center,
            });
            var revoke = Ui.Button("Widerrufen", "GhostButton", (_, _) =>
            {
                _services.Phone?.RevokeDevice(device.DeviceId);
                RefreshDevices();
            }, 12);
            Grid.SetColumn(revoke, 1);
            row.Children.Add(revoke);
            _deviceList.Children.Add(row);
        }
    }

    private static string LocalAddress()
    {
        try
        {
            foreach (var address in Dns.GetHostAddresses(Dns.GetHostName()))
            {
                if (address.AddressFamily == AddressFamily.InterNetwork && !IPAddress.IsLoopback(address))
                {
                    return address.ToString();
                }
            }
        }
        catch (Exception)
        {
        }

        return "127.0.0.1";
    }

    private UIElement BuildClipboardSection()
    {
        var panel = new StackPanel();
        panel.Children.Add(Ui.H2("Zwischenablage-Verlauf"));
        panel.Children.Add(Ui.Muted(
            "Nur lokal, standardmäßig aus. Gespeichert werden Text und Bilder der letzten Kopien. " +
            "Einträge von Passwort-Managern werden ignoriert. Nichts geht an einen Server."));
        panel.Children.Add(Ui.Row("Verlauf aktivieren", "Opt-in – ohne Haken wird nichts aufgezeichnet.",
            Ui.Toggle("", _services.Config.ClipboardHistoryEnabled, value =>
            {
                _services.Config.ClipboardHistoryEnabled = value;
                if (value)
                {
                    _services.Clipboard.Enable();
                }
                else
                {
                    _services.Clipboard.Disable();
                }

                SaveSoon();
            })));
        panel.Children.Add(Ui.Row("Verlauf löschen", $"{_services.Clipboard.Entries.Count} Einträge gespeichert.",
            Ui.Button("Löschen", "DangerButton", (_, _) => _services.Clipboard.Clear())));

        var card = Ui.Card(panel, 20);
        card.Margin = new Thickness(0, 0, 0, 14);
        var wrapper = new StackPanel();
        wrapper.Children.Add(card);
        return wrapper;
    }

    private UIElement BuildSetupSection()
    {
        var panel = new StackPanel();
        panel.Children.Add(Ui.H2("Setup teilen"));
        panel.Children.Add(Ui.Muted("Exportiert nur Darstellung – nie Konten, Tokens oder Pfade."));

        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 10, 0, 0) };
        buttons.Children.Add(Ui.Button("Exportieren", "GhostButton", (_, _) => Export()));
        var import = Ui.Button("Importieren", "GhostButton", (_, _) => Import());
        import.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(import);
        panel.Children.Add(buttons);

        var card = Ui.Card(panel, 20);
        card.Margin = new Thickness(0, 0, 0, 14);
        var wrapper = new StackPanel();
        wrapper.Children.Add(card);
        return wrapper;
    }

    private void Export()
    {
        var dialog = new SaveFileDialog
        {
            Title = "Setup teilen",
            FileName = "wallura-setup.json",
            DefaultExt = ".json",
            Filter = "JSON|*.json",
        };

        if (dialog.ShowDialog() != true)
        {
            return;
        }

        try
        {
            File.WriteAllText(dialog.FileName, _services.ExportSetup());
            _services.Say("Setup gespeichert – ohne Konten und Pfade.");
        }
        catch (Exception ex)
        {
            _services.Log("Setup exportieren", ex);
        }
    }

    private void Import()
    {
        var dialog = new OpenFileDialog { Title = "Setup laden", Filter = "JSON|*.json" };
        if (dialog.ShowDialog() != true)
        {
            return;
        }

        try
        {
            if (_services.ImportSetup(File.ReadAllText(dialog.FileName)))
            {
                Build();
            }
        }
        catch (Exception ex)
        {
            _services.Log("Setup importieren", ex);
        }
    }
}
