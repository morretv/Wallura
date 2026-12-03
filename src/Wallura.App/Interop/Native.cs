using System.Runtime.InteropServices;
using System.Text;
using Wallura.Core.Layout;

namespace Wallura.App.Interop;

internal static class Native
{
    public const int GWL_EXSTYLE = -20;
    public const int WS_EX_TOOLWINDOW = 0x00000080;
    public const int WS_EX_NOACTIVATE = 0x08000000;
    public const int WS_EX_TRANSPARENT = 0x00000020;
    public const int WS_EX_LAYERED = 0x00080000;

    public const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;
    public const int DWMWA_WINDOW_CORNER_PREFERENCE = 33;
    public const int DWMWA_SYSTEMBACKDROP_TYPE = 38;

    public const int DWMWCP_ROUND = 2;
    public const int DWMSBT_MAINWINDOW = 2; // Mica
    public const int DWMSBT_TRANSIENTWINDOW = 3; // Acrylic

    public const int ABM_GETSTATE = 0x00000004;
    public const int ABM_SETSTATE = 0x0000000A;
    public const int ABS_AUTOHIDE = 0x0000001;
    public const int ABS_ALWAYSONTOP = 0x0000002;

    public const uint SWP_NOZORDER = 0x0004;
    public const uint SWP_NOACTIVATE = 0x0010;
    public const uint SWP_SHOWWINDOW = 0x0040;

    public const int MDT_EFFECTIVE_DPI = 0;
    public const int MONITOR_DEFAULTTONEAREST = 2;

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT
    {
        public int Left, Top, Right, Bottom;
        public int Width => Right - Left;
        public int Height => Bottom - Top;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct MONITORINFOEX
    {
        public int cbSize;
        public RECT rcMonitor;
        public RECT rcWork;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string szDevice;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct APPBARDATA
    {
        public int cbSize;
        public IntPtr hWnd;
        public uint uCallbackMessage;
        public uint uEdge;
        public RECT rc;
        public IntPtr lParam;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT
    {
        public int X, Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct SYSTEM_POWER_STATUS
    {
        public byte ACLineStatus;
        public byte BatteryFlag;
        public byte BatteryLifePercent;
        public byte SystemStatusFlag;
        public int BatteryLifeTime;
        public int BatteryFullLifeTime;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct WINDOWCOMPOSITIONATTRIBDATA
    {
        public int Attribute;
        public IntPtr Data;
        public int SizeOfData;
    }

    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("dwmapi.dll")]
    public static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);

    [DllImport("user32.dll")]
    public static extern int SetWindowCompositionAttribute(IntPtr hwnd, ref WINDOWCOMPOSITIONATTRIBDATA data);

    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string? className, string? windowName);

    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr childAfter, string? className, string? windowName);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SetParent(IntPtr child, IntPtr newParent);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool SetWindowPos(IntPtr hwnd, IntPtr insertAfter, int x, int y, int cx, int cy, uint flags);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);

    [DllImport("user32.dll")]
    public static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hwnd, int command);

    [DllImport("shell32.dll")]
    public static extern IntPtr SHAppBarMessage(int message, ref APPBARDATA data);

    [DllImport("shcore.dll")]
    public static extern int GetDpiForMonitor(IntPtr monitor, int dpiType, out uint dpiX, out uint dpiY);

    [DllImport("user32.dll")]
    public static extern IntPtr MonitorFromWindow(IntPtr hwnd, int flags);

    // CharSet.Unicode ist Pflicht: GetMonitorInfoA erwartet eine 72-Byte-Struktur,
    // MONITORINFOEX (Unicode) ist 104 Byte – mit A schlägt jeder Aufruf fehl.
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool GetMonitorInfo(IntPtr monitor, ref MONITORINFOEX info);

    public delegate bool MonitorEnumProc(IntPtr monitor, IntPtr hdc, IntPtr rect, IntPtr data);

    [DllImport("user32.dll")]
    public static extern bool EnumDisplayMonitors(IntPtr hdc, IntPtr clip, MonitorEnumProc callback, IntPtr data);

    [DllImport("user32.dll")]
    public static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS status);

    [DllImport("user32.dll")]
    public static extern int GetWindowLong(IntPtr hwnd, int index);

    [DllImport("user32.dll")]
    public static extern int SetWindowLong(IntPtr hwnd, int index, int value);

    [DllImport("user32.dll")]
    public static extern bool RegisterHotKey(IntPtr hwnd, int id, uint modifiers, uint virtualKey);

    [DllImport("user32.dll")]
    public static extern bool UnregisterHotKey(IntPtr hwnd, int id);
}

/// <summary>Glas-/Mica-/Acrylic-Effekte, Titelleiste und runde Ecken – mit Rückfall.</summary>
public static class WindowEffects
{
    public static bool IsWindows11 => Environment.OSVersion.Version.Build >= 22000;

    /// <summary>Wendet den besten verfügbaren Effekt an. Fehler werden geschluckt (Rückfall „Einfach“).</summary>
    public static void Apply(IntPtr hwnd, bool glass, bool dark = true)
    {
        if (hwnd == IntPtr.Zero)
        {
            return;
        }

        TryDarkTitleBar(hwnd, dark);
        TryRoundedCorners(hwnd);

        if (!glass)
        {
            return;
        }

        if (IsWindows11)
        {
            var backdrop = Native.DWMSBT_TRANSIENTWINDOW;
            Native.DwmSetWindowAttribute(hwnd, Native.DWMWA_SYSTEMBACKDROP_TYPE, ref backdrop, sizeof(int));
        }
        else
        {
            TryAcrylic(hwnd);
        }
    }

    public static void TryDarkTitleBar(IntPtr hwnd, bool dark)
    {
        try
        {
            var value = dark ? 1 : 0;
            Native.DwmSetWindowAttribute(hwnd, Native.DWMWA_USE_IMMERSIVE_DARK_MODE, ref value, sizeof(int));
        }
        catch (DllNotFoundException)
        {
        }
        catch (EntryPointNotFoundException)
        {
        }
    }

    public static void TryRoundedCorners(IntPtr hwnd)
    {
        if (!IsWindows11)
        {
            return;
        }

        try
        {
            var preference = Native.DWMWCP_ROUND;
            Native.DwmSetWindowAttribute(hwnd, Native.DWMWA_WINDOW_CORNER_PREFERENCE, ref preference, sizeof(int));
        }
        catch (DllNotFoundException)
        {
        }
    }

    /// <summary>Windows-10-Acrylic über die nicht dokumentierte SetWindowCompositionAttribute.</summary>
    public static void TryAcrylic(IntPtr hwnd)
    {
        try
        {
            var accent = new AccentPolicy
            {
                AccentState = 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
                GradientColor = unchecked((int)0x99101828),
                AccentFlags = 2,
            };

            var size = Marshal.SizeOf<AccentPolicy>();
            var pointer = Marshal.AllocHGlobal(size);
            try
            {
                Marshal.StructureToPtr(accent, pointer, false);
                var data = new Native.WINDOWCOMPOSITIONATTRIBDATA
                {
                    Attribute = 19, // WCA_ACCENT_POLICY
                    Data = pointer,
                    SizeOfData = size,
                };
                Native.SetWindowCompositionAttribute(hwnd, ref data);
            }
            finally
            {
                Marshal.FreeHGlobal(pointer);
            }
        }
        catch (DllNotFoundException)
        {
        }
    }

    /// <summary>Klicks durchlassen bzw. wieder annehmen (für Overlays).</summary>
    public static void SetClickThrough(IntPtr hwnd, bool clickThrough)
    {
        var style = Native.GetWindowLong(hwnd, Native.GWL_EXSTYLE);
        var updated = clickThrough
            ? style | Native.WS_EX_TRANSPARENT
            : style & ~Native.WS_EX_TRANSPARENT;
        if (updated != style)
        {
            Native.SetWindowLong(hwnd, Native.GWL_EXSTYLE, updated);
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct AccentPolicy
    {
        public int AccentState;
        public int AccentFlags;
        public int GradientColor;
        public int AnimationId;
    }
}

/// <summary>Monitore mit Arbeitsbereich und Skalierung.</summary>
public static class MonitorService
{
    public static IReadOnlyList<MonitorInfo> All()
    {
        var result = new List<MonitorInfo>();
        var index = 0;

        Native.EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (monitor, _, _, _) =>
        {
            var info = new Native.MONITORINFOEX { cbSize = Marshal.SizeOf<Native.MONITORINFOEX>() };
            if (!Native.GetMonitorInfo(monitor, ref info))
            {
                return true;
            }

            var scale = 1.0;
            if (Native.GetDpiForMonitor(monitor, Native.MDT_EFFECTIVE_DPI, out var dpiX, out _) == 0 && dpiX > 0)
            {
                scale = dpiX / 96.0;
            }

            var bounds = new Rect(info.rcMonitor.Left, info.rcMonitor.Top, info.rcMonitor.Width, info.rcMonitor.Height);
            var work = new Rect(info.rcWork.Left, info.rcWork.Top, info.rcWork.Width, info.rcWork.Height);
            var primary = (info.dwFlags & 1) != 0;
            result.Add(new MonitorInfo(index++, bounds, work, scale, primary));
            return true;
        }, IntPtr.Zero);

        return result.OrderByDescending(m => m.IsPrimary).ThenBy(m => m.Bounds.X).ThenBy(m => m.Bounds.Y).ToList();
    }
}

/// <summary>
/// Blendet die Windows-Taskleiste aus und stellt sie beim Beenden wieder her. Der
/// Ausgangszustand wird auf Platte gemerkt, damit auch ein Absturz keine dauerhaft
/// verborgene Taskleiste hinterlässt.
/// </summary>
public sealed class TaskbarController
{
    private readonly string _stateFile;

    public TaskbarController(string stateFile) => _stateFile = stateFile;

    public bool Hidden { get; private set; }

    public void Hide()
    {
        try
        {
            if (File.Exists(_stateFile))
            {
                Restore(); // alten Zustand zuerst sauber übernehmen
            }

            var current = ReadState();
            File.WriteAllText(_stateFile, current.ToString());
            WriteState(current | Native.ABS_AUTOHIDE);
            Hidden = true;
        }
        catch (Exception)
        {
            Hidden = false;
        }
    }

    public void Restore()
    {
        try
        {
            if (!File.Exists(_stateFile))
            {
                return;
            }

            var saved = int.TryParse(File.ReadAllText(_stateFile).Trim(), out var value) ? value : Native.ABS_ALWAYSONTOP;
            WriteState(saved);
            File.Delete(_stateFile);
            Hidden = false;
        }
        catch (Exception)
        {
        }
    }

    /// <summary>Beim Start aufrufen: räumt einen Absturz mit ausgeblendeter Taskleiste auf.</summary>
    public void RestoreAfterCrash() => Restore();

    private static int ReadState()
    {
        var data = new Native.APPBARDATA { cbSize = Marshal.SizeOf<Native.APPBARDATA>() };
        var result = Native.SHAppBarMessage(Native.ABM_GETSTATE, ref data);
        return result.ToInt32();
    }

    private static void WriteState(int state)
    {
        var data = new Native.APPBARDATA
        {
            cbSize = Marshal.SizeOf<Native.APPBARDATA>(),
            lParam = new IntPtr(state),
        };
        Native.SHAppBarMessage(Native.ABM_SETSTATE, ref data);
    }
}
