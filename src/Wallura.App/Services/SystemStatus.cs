using System.Diagnostics;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using NAudio.CoreAudioApi;
using Wallura.App.Interop;
using Windows.Devices.Radios;

namespace Wallura.App.Services;

public sealed record PingResult(bool Ok, int Milliseconds, string Host)
{
    public static readonly PingResult None = new(false, -1, "");
}

public sealed record BatterySnapshot(bool HasBattery, int Percent, bool Charging)
{
    public static readonly BatterySnapshot None = new(false, -1, false);
}

public sealed record RadioInfo(bool Supported, bool On, string Name)
{
    public static readonly RadioInfo None = new(false, false, "");
}

public sealed record MemorySnapshot(double UsedGb, double TotalGb, double Percent)
{
    public double FreeGb => Math.Max(0, TotalGb - UsedGb);
}

public sealed record AppUsage(string Name, double MemoryMb, double CpuPercent);

/// <summary>Systemabfragen: alles asynchron und ohne Blockade der Oberfläche.</summary>
public sealed class SystemStatus : IDisposable
{
    private readonly MediaWatcher _media;
    private readonly object _gate = new();
    private ulong _lastIdle, _lastKernel, _lastUser;
    private DateTime _lastCpuSample = DateTime.MinValue;
    private double _cpuPercent;

    public SystemStatus(MediaWatcher media) => _media = media;

    public BatterySnapshot Battery()
    {
        if (!Native.GetSystemPowerStatus(out var status) || status.BatteryFlag == 128)
        {
            return BatterySnapshot.None;
        }

        return new BatterySnapshot(true, status.BatteryLifePercent > 100 ? -1 : status.BatteryLifePercent,
            status.ACLineStatus == 1);
    }

    public async Task<PingResult> PingAsync(string host, CancellationToken token = default)
    {
        var (name, port) = SplitHost(host);
        var stopwatch = Stopwatch.StartNew();
        try
        {
            using var client = new TcpClient();
            using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
            timeout.CancelAfter(TimeSpan.FromSeconds(3));
            await client.ConnectAsync(name, port, timeout.Token);
            stopwatch.Stop();
            return new PingResult(true, (int)stopwatch.ElapsedMilliseconds, host);
        }
        catch (Exception)
        {
            return new PingResult(false, -1, host);
        }
    }

    private static (string Host, int Port) SplitHost(string value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return ("1.1.1.1", 443);
        }

        var parts = value.Trim().Split(':');
        return parts.Length == 2 && int.TryParse(parts[1], out var port) ? (parts[0], port) : (value.Trim(), 443);
    }

    public MemorySnapshot Memory()
    {
        var status = new MEMORYSTATUSEX { dwLength = (uint)Marshal.SizeOf<MEMORYSTATUSEX>() };
        if (!GlobalMemoryStatusEx(ref status))
        {
            return new MemorySnapshot(0, 0, 0);
        }

        const double gb = 1024.0 * 1024 * 1024;
        var total = status.ullTotalPhys / gb;
        var free = status.ullAvailPhys / gb;
        return new MemorySnapshot(total - free, total, total <= 0 ? 0 : (total - free) / total * 100);
    }

    public double CpuPercent()
    {
        try
        {
            if (!GetSystemTimes(out var idle, out var kernel, out var user))
            {
                return _cpuPercent;
            }

            var idleTicks = ToUInt64(idle);
            var kernelTicks = ToUInt64(kernel);
            var userTicks = ToUInt64(user);

            if (_lastCpuSample == DateTime.MinValue)
            {
                _lastIdle = idleTicks;
                _lastKernel = kernelTicks;
                _lastUser = userTicks;
                _lastCpuSample = DateTime.UtcNow;
                return 0;
            }

            var idleDelta = idleTicks - _lastIdle;
            var totalDelta = (kernelTicks - _lastKernel) + (userTicks - _lastUser);
            _lastIdle = idleTicks;
            _lastKernel = kernelTicks;
            _lastUser = userTicks;
            _lastCpuSample = DateTime.UtcNow;

            if (totalDelta > 0)
            {
                _cpuPercent = Math.Clamp((totalDelta - idleDelta) * 100.0 / totalDelta, 0, 100);
            }
        }
        catch (Exception)
        {
        }

        return _cpuPercent;
    }

    public IReadOnlyList<AppUsage> TopApps(int count = 6)
    {
        var list = new List<AppUsage>();
        foreach (var process in Process.GetProcesses())
        {
            try
            {
                if (process.WorkingSet64 <= 0)
                {
                    continue;
                }

                list.Add(new AppUsage(process.ProcessName, process.WorkingSet64 / (1024.0 * 1024), 0));
            }
            catch (Exception)
            {
            }
            finally
            {
                process.Dispose();
            }
        }

        return list
            .GroupBy(a => a.Name, StringComparer.OrdinalIgnoreCase)
            .Select(g => new AppUsage(g.Key, g.Sum(x => x.MemoryMb), 0))
            .OrderByDescending(a => a.MemoryMb)
            .Take(count)
            .ToList();
    }

    public TimeSpan Uptime() => TimeSpan.FromMilliseconds(Environment.TickCount64);

    /// <summary>Lautstärke 0–100 und Name des Ausgabegeräts über Windows Core Audio.</summary>
    public (int Volume, bool Muted, string Device) Audio()
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var device = enumerator.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            return ((int)Math.Round(device.AudioEndpointVolume.MasterVolumeLevelScalar * 100),
                device.AudioEndpointVolume.Mute, device.FriendlyName);
        }
        catch (Exception)
        {
            return (0, false, "");
        }
    }

    public void SetVolume(int percent)
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var device = enumerator.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            device.AudioEndpointVolume.MasterVolumeLevelScalar = Math.Clamp(percent, 0, 100) / 100f;
            device.AudioEndpointVolume.Mute = percent == 0;
        }
        catch (Exception)
        {
        }
    }

    public async Task<RadioInfo> WifiAsync()
    {
        try
        {
            var radios = await Radio.GetRadiosAsync();
            var wifi = radios.FirstOrDefault(r => r.Kind == RadioKind.WiFi);
            return wifi is null
                ? RadioInfo.None
                : new RadioInfo(true, wifi.State == Windows.Devices.Radios.RadioState.On, "WLAN");
        }
        catch (Exception)
        {
            return RadioInfo.None;
        }
    }

    public async Task<RadioInfo> BluetoothAsync()
    {
        try
        {
            var radios = await Radio.GetRadiosAsync();
            var bluetooth = radios.FirstOrDefault(r => r.Kind == RadioKind.Bluetooth);
            return bluetooth is null
                ? RadioInfo.None
                : new RadioInfo(true, bluetooth.State == Windows.Devices.Radios.RadioState.On, "Bluetooth");
        }
        catch (Exception)
        {
            return RadioInfo.None;
        }
    }

    public async Task<bool> ToggleRadioAsync(RadioKind kind)
    {
        try
        {
            var radios = await Radio.GetRadiosAsync();
            var radio = radios.FirstOrDefault(r => r.Kind == kind);
            if (radio is null)
            {
                return false;
            }

            var target = radio.State == Windows.Devices.Radios.RadioState.On
                ? Windows.Devices.Radios.RadioState.Off
                : Windows.Devices.Radios.RadioState.On;
            var result = await radio.SetStateAsync(target);
            return result == RadioAccessStatus.Allowed;
        }
        catch (Exception)
        {
            return false;
        }
    }

    private static ulong ToUInt64(FILETIME time) => ((ulong)(uint)time.dwHighDateTime << 32) | (uint)time.dwLowDateTime;

    [StructLayout(LayoutKind.Sequential)]
    private struct FILETIME
    {
        public int dwLowDateTime;
        public int dwHighDateTime;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MEMORYSTATUSEX
    {
        public uint dwLength;
        public uint dwMemoryLoad;
        public ulong ullTotalPhys;
        public ulong ullAvailPhys;
        public ulong ullTotalPageFile;
        public ulong ullAvailPageFile;
        public ulong ullTotalVirtual;
        public ulong ullAvailVirtual;
        public ulong ullAvailExtendedVirtual;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX status);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetSystemTimes(out FILETIME idle, out FILETIME kernel, out FILETIME user);

    public void Dispose()
    {
    }
}
