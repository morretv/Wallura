using System.Text;

namespace Wallura.Core.Accounts;

/// <summary>
/// Namensregeln, identisch zum Server: NFKC, ohne Leerzeichen, Punkte, Unterstriche
/// und Bindestriche, kleingeschrieben. <c>Morre.Tv</c>, <c>morre_tv</c> und
/// <c>MORRETV</c> sind damit alle derselbe reservierte Name.
/// </summary>
public static class NameRules
{
    public const string AdminName = "MorreTv";

    private static readonly HashSet<string> ReservedKeys = new(StringComparer.Ordinal)
    {
        "morretv", "admin", "administrator", "root", "system", "wallura", "support",
    };

    public static string Normalize(string? name)
    {
        if (string.IsNullOrWhiteSpace(name))
        {
            return string.Empty;
        }

        var normalized = name.Normalize(NormalizationForm.FormKC);
        var builder = new StringBuilder(normalized.Length);
        foreach (var ch in normalized)
        {
            if (char.IsWhiteSpace(ch) || ch is '.' or '_' or '-')
            {
                continue;
            }

            builder.Append(char.ToLowerInvariant(ch));
        }

        return builder.ToString();
    }

    public static bool IsReserved(string? name) => ReservedKeys.Contains(Normalize(name));

    /// <summary>Nur dieser Name darf Administrator sein – und nur mit Server-Token.</summary>
    public static bool IsAdminName(string? name)
        => string.Equals(Normalize(name), "morretv", StringComparison.Ordinal);

    public static IReadOnlyCollection<string> ReservedNames { get; } = new[]
    {
        "MorreTv", "admin", "administrator", "root", "system", "wallura", "support",
    };
}
