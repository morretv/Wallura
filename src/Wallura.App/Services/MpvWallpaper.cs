using System.Diagnostics;
using System.IO.Pipes;
using System.Text;
using Wallura.App.Interop;
using Wallura.Core.Layout;

namespace Wallura.App.Services;

/// <summary>
/// Startet <c>mpv.exe</c> je Monitor und hängt das Fenster hinter die Desktop-Symbole.
/// Das Wallpaper rendert weiterhin mpv – wie in der Python-Fassung.
/// </summary>
public sealed class MpvWallpaper : IDisposable
{
    private readonly string _toolsDirectory;
    private readonly string _logDirectory;
    private readonly List<Instance> _instances = new();
    private readonly object _gate = new();
    private bool _paused;

    public MpvWallpaper(string toolsDirectory, string logDirectory)
    {
        _toolsDirectory = toolsDirectory;
        _logDirectory = logDirectory;
    }

    public string? LastError { get; private set; }

    public bool IsRunning
    {
        get
        {
            lock (_gate)
            {
                return _instances.Any(i => i.Process is { HasExited: false });
            }
        }
    }

    public void Start(
        IReadOnlyList<(int Monitor, Rect Bounds, string Source)> assignments,
        int volume,
        string fit,
        bool muted,
        string? extraPath)
    {
        Stop();
        Directory.CreateDirectory(_logDirectory);

        var mpv = FindMpv(extraPath);
        if (mpv is null)
        {
            LastError = $"mpv.exe nicht gefunden (gesucht in {_toolsDirectory}).";
            return;
        }

        foreach (var (monitor, bounds, source) in assignments)
        {
            if (string.IsNullOrWhiteSpace(source))
            {
                continue;
            }

            try
            {
                var instance = LaunchForMonitor(mpv, monitor, bounds, source, volume, fit, muted);
                lock (_gate)
                {
                    _instances.Add(instance);
                }
            }
            catch (Exception ex)
            {
                LastError = $"mpv auf Monitor {monitor + 1}: {ex.Message}";
            }
        }

        if (_paused && _instances.Count > 0)
        {
            SetPause(true);
        }
    }

    public string? FindMpv(string? extraPath)
    {
        var candidates = new List<string>();
        if (!string.IsNullOrWhiteSpace(extraPath))
        {
            candidates.Add(extraPath);
        }

        candidates.Add(Path.Combine(_toolsDirectory, "mpv.exe"));

        var appDirectory = AppContext.BaseDirectory;
        candidates.Add(Path.Combine(appDirectory, "tools", "mpv.exe"));

        foreach (var candidate in candidates)
        {
            if (File.Exists(candidate))
            {
                return candidate;
            }
        }

        return null;
    }

    private Instance LaunchForMonitor(
        string mpvPath, int monitor, Rect bounds, string source, int volume, string fit, bool muted)
    {
        var title = $"Wallura-{Environment.ProcessId}-{monitor}";
        var pipe = $"wallura-{Environment.ProcessId}-{monitor}";
        var log = Path.Combine(_logDirectory, $"mpv_{monitor}.log");

        var args = new List<string>
        {
            "--no-config",
            "--idle=yes",
            "--loop-file=inf",
            "--no-osc",
            "--no-osd-bar",
            "--no-border",
            "--ontop=no",
            "--focus-on-open=no",
            "--input-ipc-server=\\\\.\\pipe\\" + pipe,
            $"--title={title}",
            $"--log-file=\"{log}\"",
            "--hwdec=auto-safe",
            "--no-stop-screensaver",
            "--cursor-autohide=always",
            $"--volume={Math.Clamp(volume, 0, 100)}",
            muted || volume == 0 ? "--aid=no" : "--aid=auto",
            fit switch
            {
                "contain" => "--panscan=0.0 --keepaspect=yes",
                "stretch" => "--keepaspect=no",
                _ => "--panscan=1.0 --keepaspect=yes",
            },
            source,
        };

        var startInfo = new ProcessStartInfo(mpvPath)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            WorkingDirectory = Path.GetDirectoryName(mpvPath) ?? AppContext.BaseDirectory,
            Arguments = string.Join(' ', args),
        };

        var process = Process.Start(startInfo) ?? throw new InvalidOperationException("mpv konnte nicht gestartet werden.");

        var hwnd = WaitForWindow(title, TimeSpan.FromSeconds(6));
        if (hwnd == IntPtr.Zero)
        {
            throw new InvalidOperationException("mpv-Fenster erschien nicht.");
        }

        Embed(hwnd, bounds);
        return new Instance(process, hwnd, pipe, monitor);
    }

    private static IntPtr WaitForWindow(string title, TimeSpan timeout)
    {
        var deadline = DateTime.UtcNow + timeout;
        while (DateTime.UtcNow < deadline)
        {
            var hwnd = Native.FindWindow(null, title);
            if (hwnd != IntPtr.Zero)
            {
                return hwnd;
            }

            Thread.Sleep(120);
        }

        return IntPtr.Zero;
    }

    /// <summary>Hängt das Fenster in WorkerW (hinter den Symbolen) bzw. in Progman (24H2).</summary>
    private static void Embed(IntPtr hwnd, Rect bounds)
    {
        var parent = FindWallpaperParent();
        Native.SetParent(hwnd, parent);
        Native.SetWindowPos(hwnd, IntPtr.Zero,
            (int)bounds.X, (int)bounds.Y, (int)bounds.Width, (int)bounds.Height,
            Native.SWP_NOACTIVATE | Native.SWP_SHOWWINDOW);
    }

    private static IntPtr FindWallpaperParent()
    {
        var progman = Native.FindWindow("Progman", null);

        // 0x052C startet den WorkerW-Aufbau (klassisch und 24H2).
        foreach (var (wParam, lParam) in new[] { (0, 0), (0xD, 0), (0xD, 1) })
        {
            Native.SendMessageTimeout(progman, 0x052C, new IntPtr(wParam), new IntPtr(lParam), 0, 1000, out _);
        }

        var found = IntPtr.Zero;
        Native.EnumWindows((hwnd, _) =>
        {
            if (Native.FindWindowEx(hwnd, IntPtr.Zero, "SHELLDLL_DefView", null) != IntPtr.Zero)
            {
                var worker = Native.FindWindowEx(IntPtr.Zero, hwnd, "WorkerW", null);
                if (worker != IntPtr.Zero)
                {
                    found = worker;
                }
            }

            return true;
        }, IntPtr.Zero);

        return found != IntPtr.Zero ? found : progman;
    }

    public void SetPause(bool pause)
    {
        _paused = pause;
        foreach (var instance in Snapshot())
        {
            SendCommand(instance, "set pause " + (pause ? "yes" : "no"));
        }
    }

    public void SetVolume(int volume)
    {
        foreach (var instance in Snapshot())
        {
            SendCommand(instance, $"set volume {Math.Clamp(volume, 0, 100)}");
        }
    }

    public void Reload()
    {
        foreach (var instance in Snapshot())
        {
            SendCommand(instance, "playlist-next force");
        }
    }

    /// <summary>Prüft tote mpv-Prozesse; der Aufrufer startet bei Bedarf neu.</summary>
    public bool AnyCrashed()
    {
        lock (_gate)
        {
            return _instances.Any(i => i.Process.HasExited);
        }
    }

    private List<Instance> Snapshot()
    {
        lock (_gate)
        {
            return _instances.Where(i => i.Process is { HasExited: false }).ToList();
        }
    }

    private static void SendCommand(Instance instance, string command)
    {
        try
        {
            using var pipe = new NamedPipeClientStream(".", instance.Pipe, PipeDirection.Out);
            pipe.Connect(400);
            var payload = Encoding.UTF8.GetBytes(command + "\n");
            pipe.Write(payload, 0, payload.Length);
        }
        catch (Exception)
        {
            // mpv antwortet nicht – beim nächsten Neustart wieder.
        }
    }

    public void Stop()
    {
        List<Instance> instances;
        lock (_gate)
        {
            instances = _instances.ToList();
            _instances.Clear();
        }

        foreach (var instance in instances)
        {
            try
            {
                if (!instance.Process.HasExited)
                {
                    instance.Process.Kill(entireProcessTree: true);
                    instance.Process.WaitForExit(2000);
                }
            }
            catch (Exception)
            {
            }

            instance.Process.Dispose();
        }
    }

    public void Dispose() => Stop();

    private sealed record Instance(Process Process, IntPtr Hwnd, string Pipe, int Monitor);
}
