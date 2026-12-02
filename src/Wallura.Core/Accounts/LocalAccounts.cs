using System.Text.Json.Nodes;

namespace Wallura.Core.Accounts;

/// <summary>
/// Migration lokaler Konten: Rollen aus einer Datei werden nie übernommen. Alle lokalen
/// Konten sind <c>user</c>; Administrator wird man ausschließlich durch eine gültige
/// Anmeldung als <c>MorreTv</c> beim Server.
/// </summary>
public static class LocalAccounts
{
    public const string GuestName = "Gast";

    /// <summary>Setzt jede gefundene Rolle auf <c>user</c>. Liefert die Anzahl geänderter Rollen.</summary>
    public static int DowngradeRoles(JsonNode? node)
    {
        var changed = 0;
        Walk(node, ref changed);
        return changed;
    }

    private static void Walk(JsonNode? node, ref int changed)
    {
        switch (node)
        {
            case JsonObject obj:
                if (obj["role"] is JsonValue role && role.TryGetValue<string>(out var value)
                    && !string.Equals(value, "user", StringComparison.Ordinal))
                {
                    obj["role"] = "user";
                    changed++;
                }

                foreach (var pair in obj.ToList())
                {
                    Walk(pair.Value, ref changed);
                }

                break;
            case JsonArray array:
                foreach (var child in array)
                {
                    Walk(child, ref changed);
                }

                break;
        }
    }

    /// <summary>Lädt <c>accounts.json</c>, stuft Rollen herab und speichert nur bei Änderung.</summary>
    public static int MigrateFile(string path)
    {
        if (!File.Exists(path))
        {
            return 0;
        }

        JsonNode? root;
        try
        {
            root = JsonNode.Parse(File.ReadAllText(path));
        }
        catch (Exception)
        {
            return 0;
        }

        var changed = DowngradeRoles(root);
        if (changed > 0 && root is not null)
        {
            var temporary = path + ".tmp";
            File.WriteAllText(temporary, root.ToJsonString(new System.Text.Json.JsonSerializerOptions { WriteIndented = true }));
            File.Move(temporary, path, overwrite: true);
            return changed;
        }

        return changed;
    }
}
