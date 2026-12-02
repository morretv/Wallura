using System.Net;
using System.Net.Sockets;

namespace Wallura.Phone;

/// <summary>
/// Nur lokale Netze: Loopback, RFC1918 und IPv6-ULA/Link-Local. Alles andere wird
/// abgelehnt, damit das Dashboard nie aus dem Internet erreichbar ist.
/// </summary>
public static class PrivateNetwork
{
    public static bool IsPrivate(IPAddress? address)
    {
        if (address is null)
        {
            return false;
        }

        if (address.IsIPv4MappedToIPv6)
        {
            address = address.MapToIPv4();
        }

        if (IPAddress.IsLoopback(address))
        {
            return true;
        }

        if (address.AddressFamily == AddressFamily.InterNetwork)
        {
            var b = address.GetAddressBytes();
            return b[0] switch
            {
                10 => true,                                   // 10.0.0.0/8
                172 => b[1] >= 16 && b[1] <= 31,              // 172.16.0.0/12
                192 => b[1] == 168,                           // 192.168.0.0/16
                169 => b[1] == 254,                           // Link-Local
                _ => false,
            };
        }

        if (address.AddressFamily == AddressFamily.InterNetworkV6)
        {
            var b = address.GetAddressBytes();
            // fc00::/7 (Unique Local) und fe80::/10 (Link-Local).
            if ((b[0] & 0xFE) == 0xFC)
            {
                return true;
            }

            return b[0] == 0xFE && (b[1] & 0xC0) == 0x80;
        }

        return false;
    }

    public static bool IsPrivate(string? address)
        => IPAddress.TryParse(address, out var parsed) && IsPrivate(parsed);
}
