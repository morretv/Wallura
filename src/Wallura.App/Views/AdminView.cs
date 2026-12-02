using System.Windows;
using System.Windows.Controls;
using Wallura.App.Dialogs;
using Wallura.App.Services;
using Wallura.Core.Accounts;

namespace Wallura.App.Views;

/// <summary>
/// Konten-Übersicht. Sie erscheint nur, wenn der Server die Anmeldung als MorreTv
/// bestätigt hat – die Rolle kommt nie aus einer lokalen Datei.
/// </summary>
public sealed class AdminView : UserControl
{
    private readonly AppServices _services;
    private readonly StackPanel _root = new();

    public AdminView(AppServices services)
    {
        _services = services;
        Content = new ScrollViewer
        {
            Content = _root,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Padding = new Thickness(0, 0, 12, 24),
        };
        Build();
    }

    private void Build()
    {
        _root.Children.Clear();
        _root.Children.Add(Ui.H1("Übersicht"));
        _root.Children.Add(Ui.Body("Nur das Konto MorreTv ist Administrator. Die Entscheidung trifft der Server."));

        if (!_services.IsAdmin)
        {
            BuildLogin();
            return;
        }

        BuildAccounts();
    }

    private void BuildLogin()
    {
        var panel = new StackPanel { MaxWidth = 460, HorizontalAlignment = HAlign.Left };
        panel.Children.Add(Ui.H2("Als Administrator anmelden"));
        panel.Children.Add(Ui.Muted("Name: MorreTv · Das Passwort wird nur an den Server gesendet."));

        var password = Ui.Password(260);
        panel.Children.Add(Ui.Row("Passwort", "", password));

        var error = new TextBlock
        {
            Style = Ui.Style("Muted"),
            Foreground = Ui.Brush("DangerBrush"),
            Margin = new Thickness(0, 8, 0, 0),
            TextWrapping = TextWrapping.Wrap,
        };
        panel.Children.Add(error);

        var button = Ui.Button("Anmelden", "PrimaryButton");
        button.Margin = new Thickness(0, 12, 0, 0);
        button.Click += async (_, _) =>
        {
            if (password.Password.Length == 0)
            {
                error.Text = "Bitte das Admin-Passwort eingeben.";
                return;
            }

            button.IsEnabled = false;
            var ok = await _services.AdminLoginAsync(password.Password);
            button.IsEnabled = true;

            if (!ok)
            {
                error.Text = "Anmeldung fehlgeschlagen.";
                return;
            }

            Build();
        };
        panel.Children.Add(button);

        var card = Ui.Card(panel);
        card.Margin = new Thickness(0, 14, 0, 0);
        _root.Children.Add(card);
    }

    private void BuildAccounts()
    {
        var header = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 14, 0, 10) };
        header.Children.Add(Ui.Button("Aktualisieren", "GhostButton", async (_, _) => await LoadAsync()));

        var revoke = Ui.Button("Alle Admin-Tokens widerrufen", "DangerButton", async (_, _) =>
        {
            if (MessageBox.Show("Alle Admin-Tokens widerrufen? Du musst dich danach neu anmelden.",
                    "Tokens widerrufen", MessageBoxButton.YesNo, MessageBoxImage.Warning) != MessageBoxResult.Yes)
            {
                return;
            }

            try
            {
                await _services.Admin.RevokeAllTokensAsync();
                await _services.AdminLogoutAsync();
                Build();
            }
            catch (Exception ex)
            {
                _services.Log("Tokens widerrufen", ex);
                MessageBox.Show("Widerrufen fehlgeschlagen.", "Wallura", MessageBoxButton.OK, MessageBoxImage.Warning);
            }
        });
        revoke.Margin = new Thickness(8, 0, 0, 0);
        header.Children.Add(revoke);

        var logout = Ui.Button("Abmelden", "GhostButton", async (_, _) =>
        {
            await _services.AdminLogoutAsync();
            Build();
        });
        logout.Margin = new Thickness(8, 0, 0, 0);
        header.Children.Add(logout);
        _root.Children.Add(header);

        var list = new StackPanel();
        list.Children.Add(Ui.Muted("Wird geladen …"));
        _root.Children.Add(Ui.Card(list));

        _ = LoadAsync(list);
    }

    private async Task LoadAsync(StackPanel? target = null)
    {
        target ??= _root.Children.OfType<Border>().LastOrDefault()?.Child as StackPanel;
        if (target is null)
        {
            return;
        }

        IReadOnlyList<DeviceEntry> accounts;
        try
        {
            accounts = await _services.Admin.GetAccountsAsync();
        }
        catch (Exception ex)
        {
            _services.Log("Konten laden", ex);
            target.Children.Clear();
            target.Children.Add(Ui.Muted("Konten konnten nicht geladen werden."));
            return;
        }

        target.Children.Clear();

        if (accounts.Count == 0)
        {
            target.Children.Add(Ui.Muted("Noch keine Konten oder Geräte gemeldet."));
            return;
        }

        foreach (var group in accounts.GroupBy(a => a.Name, StringComparer.OrdinalIgnoreCase))
        {
            target.Children.Add(BuildAccountRow(group.Key, group.ToList()));
            target.Children.Add(Ui.Separator());
        }
    }

    private UIElement BuildAccountRow(string name, IReadOnlyList<DeviceEntry> devices)
    {
        var premium = devices.Any(d => d.Premium);
        var locked = devices.Any(d => d.Locked);

        var panel = new StackPanel { Margin = new Thickness(0, 2, 0, 2) };

        var head = new StackPanel { Orientation = Orientation.Horizontal };
        head.Children.Add(new TextBlock
        {
            Text = name,
            FontSize = 15,
            FontWeight = FontWeights.SemiBold,
            Foreground = Ui.Brush("TextBrush"),
            VerticalAlignment = VAlign.Center,
        });

        if (premium)
        {
            head.Children.Add(Spaced(Ui.Pill("Premium", Ui.Brush("AccentDarkBrush"), Ui.Brush("AccentSoftBrush"))));
        }

        if (locked)
        {
            head.Children.Add(Spaced(Ui.Pill("Gesperrt", Ui.Brush("DangerBrush"), Ui.Brush("BgBrush"))));
        }

        head.Children.Add(new TextBlock
        {
            Text = $"· {devices.Count} Gerät(e)",
            Style = Ui.Style("Muted"),
            Margin = new Thickness(10, 0, 0, 0),
            VerticalAlignment = VAlign.Center,
        });
        panel.Children.Add(head);

        foreach (var device in devices)
        {
            panel.Children.Add(new TextBlock
            {
                Text = $"{device.Device} · {device.Platform} · v{device.Version} · zuletzt {device.LastSeen}",
                Style = Ui.Style("Muted"),
                Margin = new Thickness(0, 2, 0, 0),
            });
        }

        var actions = new WrapPanel { Margin = new Thickness(0, 8, 0, 0) };
        actions.Children.Add(SmallButton(premium ? "Premium entziehen" : "Premium geben", async () =>
        {
            await _services.Admin.SetPremiumAsync(name, !premium);
            await ReloadAsync();
        }));
        actions.Children.Add(SmallButton(locked ? "Entsperren" : "Sperren", async () =>
        {
            await _services.Admin.SetLockedAsync(name, !locked);
            await ReloadAsync();
        }));
        actions.Children.Add(SmallButton("Passwort zurücksetzen", async () =>
        {
            var value = TextPrompt.Ask(Window.GetWindow(this), "Passwort zurücksetzen",
                $"Neues Passwort für {name}:", secret: true);
            if (!string.IsNullOrWhiteSpace(value))
            {
                await _services.Admin.ResetPasswordAsync(name, value);
                _services.Say("Passwort zurückgesetzt.");
            }
        }));
        actions.Children.Add(SmallButton("Alle Sitzungen widerrufen", async () =>
        {
            await _services.Admin.RevokeAllTokensAsync(includeSessions: true);
            _services.Say("Alle Konten-Sitzungen widerrufen.");
        }));
        actions.Children.Add(SmallButton("Löschen", async () =>
        {
            if (MessageBox.Show($"Konto „{name}“ mit Geräten, Bibliothek und Dateien löschen?",
                    "Konto löschen", MessageBoxButton.YesNo, MessageBoxImage.Warning) != MessageBoxResult.Yes)
            {
                return;
            }

            await _services.Admin.DeleteAccountAsync(name);
            await ReloadAsync();
        }, danger: true));

        panel.Children.Add(actions);
        return panel;
    }

    private static Border Spaced(Border pill)
    {
        pill.Margin = new Thickness(8, 0, 0, 0);
        return pill;
    }

    private static Button SmallButton(string text, Func<Task> action, bool danger = false)
    {
        var button = Ui.Button(text, danger ? "DangerButton" : "GhostButton", null, 11.5);
        button.Padding = new Thickness(10, 5, 10, 5);
        button.Margin = new Thickness(0, 0, 6, 6);
        button.Click += async (_, _) =>
        {
            try
            {
                await action();
            }
            catch (Exception)
            {
                MessageBox.Show("Aktion fehlgeschlagen. Einzelheiten stehen in error.log.",
                    "Wallura", MessageBoxButton.OK, MessageBoxImage.Warning);
            }
        };
        return button;
    }

    private async Task ReloadAsync()
    {
        try
        {
            await _services.RefreshAdminStateAsync();
            Build();
        }
        catch (Exception ex)
        {
            _services.Log("Admin neu laden", ex);
        }
    }
}
