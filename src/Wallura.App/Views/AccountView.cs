using System.Windows;
using System.Windows.Controls;
using Wallura.App.Services;
using Wallura.Core.Accounts;

namespace Wallura.App.Views;

public sealed class AccountView : UserControl
{
    private readonly AppServices _services;
    private readonly TextBox _name;
    private readonly PasswordBox _password;
    private readonly TextBlock _result;
    private readonly TextBlock _local;

    public AccountView(AppServices services)
    {
        _services = services;

        var panel = new StackPanel { MaxWidth = 720, HorizontalAlignment = HAlign.Left };
        panel.Children.Add(Ui.H1("Konto"));
        panel.Children.Add(Ui.Body("Wallura funktioniert ohne Anmeldung. Ein Konto schaltet Premium frei und hält den Stand auf allen PCs aktuell."));

        var local = new StackPanel();
        local.Children.Add(Ui.H2("Dieser PC"));
        _local = new TextBlock
        {
            Text = $"Angemeldet als {LocalAccounts.GuestName}",
            Style = Ui.Style("H2"),
            FontSize = 16,
            Foreground = Ui.Brush("AccentSoftBrush"),
            Margin = new Thickness(0, 2, 0, 4),
        };
        local.Children.Add(_local);
        local.Children.Add(Ui.Muted($"Gerät: {Environment.MachineName} · Wallura {AppServices.Version}"));
        panel.Children.Add(WithSpacing(Ui.Card(local)));

        var login = new StackPanel();
        login.Children.Add(Ui.H2("Wallura-Konto"));
        login.Children.Add(Ui.Muted("Name und Passwort werden nur an den Kontenserver gesendet."));

        _name = Ui.Input("", 260);
        login.Children.Add(Ui.Row("Name", "", _name));
        _password = Ui.Password(260);
        login.Children.Add(Ui.Row("Passwort", "", _password));

        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 10, 0, 0) };
        buttons.Children.Add(Ui.Button("Anmelden", "PrimaryButton", async (_, _) => await LoginAsync()));
        var register = Ui.Button("Konto anlegen", "GhostButton", async (_, _) => await RegisterAsync());
        register.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(register);
        var status = Ui.Button("Status abrufen", "GhostButton", async (_, _) => await StatusAsync());
        status.Margin = new Thickness(8, 0, 0, 0);
        buttons.Children.Add(status);
        login.Children.Add(buttons);

        _result = new TextBlock
        {
            Text = "",
            Style = Ui.Style("Muted"),
            Margin = new Thickness(0, 12, 0, 0),
            TextWrapping = TextWrapping.Wrap,
        };
        login.Children.Add(_result);
        panel.Children.Add(WithSpacing(Ui.Card(login)));

        var logout = new StackPanel();
        logout.Children.Add(Ui.H2("Abmelden"));
        logout.Children.Add(Ui.Muted("Löscht die Sitzung auf diesem PC. Das Wallpaper bleibt."));
        var logoutButton = Ui.Button("Abmelden", "GhostButton", (_, _) =>
        {
            _services.ClearSession();
            _local.Text = $"Angemeldet als {LocalAccounts.GuestName}";
            _result.Text = "Abgemeldet.";
        });
        logoutButton.Margin = new Thickness(0, 10, 0, 0);
        logout.Children.Add(logoutButton);
        panel.Children.Add(WithSpacing(Ui.Card(logout)));

        Content = new ScrollViewer
        {
            Content = panel,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Padding = new Thickness(0, 0, 12, 24),
        };

        var session = services.LoadSession();
        if (!string.IsNullOrEmpty(session.Name))
        {
            _local.Text = $"Angemeldet als {session.Name}";
            _name.Text = session.Name;
        }
    }

    private static StackPanel WithSpacing(Border card)
    {
        card.Margin = new Thickness(0, 0, 0, 14);
        var wrapper = new StackPanel();
        wrapper.Children.Add(card);
        return wrapper;
    }

    private async Task LoginAsync()
    {
        var name = _name.Text.Trim();
        var password = _password.Password;
        if (name.Length == 0 || password.Length == 0)
        {
            _result.Text = "Bitte Name und Passwort eingeben.";
            return;
        }

        try
        {
            var token = await _services.Admin.AccountLoginAsync(name, password);
            _services.SaveSession(name, token);
            _local.Text = $"Angemeldet als {name}";
            await StatusAsync();
        }
        catch (CloudException ex)
        {
            _result.Text = ex.Message;
        }
        catch (Exception ex)
        {
            _services.Log("Konto anmelden", ex);
            _result.Text = "Anmeldung nicht möglich. Besteht eine Internetverbindung?";
        }
    }

    private async Task RegisterAsync()
    {
        var name = _name.Text.Trim();
        var password = _password.Password;
        if (name.Length < 2 || password.Length < 8)
        {
            _result.Text = "Name mindestens 2 Zeichen, Passwort mindestens 8 Zeichen.";
            return;
        }

        if (NameRules.IsReserved(name))
        {
            _result.Text = "Dieser Name ist reserviert.";
            return;
        }

        try
        {
            var token = await _services.Admin.AccountRegisterAsync(name, password);
            _services.SaveSession(name, token);
            _local.Text = $"Angemeldet als {name}";
            _result.Text = "Konto angelegt.";
        }
        catch (CloudException ex)
        {
            _result.Text = ex.Message;
        }
        catch (Exception ex)
        {
            _services.Log("Konto anlegen", ex);
            _result.Text = "Konto konnte nicht angelegt werden.";
        }
    }

    private async Task StatusAsync()
    {
        var name = _name.Text.Trim();
        if (name.Length == 0)
        {
            _result.Text = "Bitte einen Namen eingeben.";
            return;
        }

        try
        {
            var status = await _services.Admin.GetStatusAsync(name);
            _result.Text = status.Locked
                ? "Dieses Konto ist gesperrt."
                : status.Premium
                    ? "Premium aktiv."
                    : "Kein Premium aktiv.";
        }
        catch (Exception ex)
        {
            _services.Log("Kontostatus", ex);
            _result.Text = "Status konnte nicht abgerufen werden.";
        }
    }
}
