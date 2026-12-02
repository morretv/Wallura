using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Interop;

namespace Wallura.App.Services;

public sealed record ClipboardEntry(
    string Id,
    string Kind,
    string Title,
    string Text,
    DateTime Time,
    string Preview)
{
    public bool IsText => Kind == "Text";
    public bool IsLink => Kind == "Link";
    public bool IsImage => Kind == "Bild";
}

/// <summary>
/// Lokaler Zwischenablage-Verlauf über <c>AddClipboardFormatListener</c> in einem
/// unsichtbaren Nachrichtenfenster. Standardmäßig aus, nichts verlässt den PC.
/// Einträge, die ein Passwort-Manager mit
/// <c>ExcludeClipboardContentFromMonitorProcessing</c> markiert, werden ignoriert.
/// </summary>
public sealed class ClipboardHistory : IDisposable
{
    private const int WM_CLIPBOARDUPDATE = 0x031D;
    private const int MaxEntries = 200;
    private const int MaxTextLength = 4000;
    private const string ExcludeFormat = "ExcludeClipboardContentFromMonitorProcessing";

    private readonly List<ClipboardEntry> _entries = new();
    private readonly object _gate = new();
    private HwndSource? _source;
    private bool _enabled;

    public event Action? Changed;

    public bool Enabled => _enabled;

    public IReadOnlyList<ClipboardEntry> Entries
    {
        get
        {
            lock (_gate)
            {
                return _entries.ToList();
            }
        }
    }

    public void Enable()
    {
        if (_enabled)
        {
            return;
        }

        _enabled = true;
        var parameters = new HwndSourceParameters("WalluraClipboardListener")
        {
            Width = 0,
            Height = 0,
            WindowStyle = 0,
            ParentWindow = new IntPtr(-3), // HWND_MESSAGE
        };

        _source = new HwndSource(parameters);
        _source.AddHook(WndProc);
        AddClipboardFormatListener(_source.Handle);
    }

    public void Disable()
    {
        if (!_enabled)
        {
            return;
        }

        _enabled = false;
        if (_source is not null)
        {
            RemoveClipboardFormatListener(_source.Handle);
            _source.RemoveHook(WndProc);
            _source.Dispose();
            _source = null;
        }
    }

    public void Clear()
    {
        lock (_gate)
        {
            _entries.Clear();
        }

        Changed?.Invoke();
    }

    public void Remove(string id)
    {
        lock (_gate)
        {
            _entries.RemoveAll(e => e.Id == id);
        }

        Changed?.Invoke();
    }

    public void Pin(ClipboardEntry entry)
    {
        try
        {
            if (entry.IsText || entry.IsLink)
            {
                Clipboard.SetText(entry.Text);
            }
        }
        catch (Exception)
        {
            // Zwischenablage kann kurz gesperrt sein.
        }
    }

    private IntPtr WndProc(IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (message == WM_CLIPBOARDUPDATE)
        {
            Capture();
        }

        return IntPtr.Zero;
    }

    private void Capture()
    {
        try
        {
            var data = Clipboard.GetDataObject();
            if (data is null || data.GetDataPresent(ExcludeFormat))
            {
                return;
            }

            if (data.GetDataPresent(DataFormats.Bitmap))
            {
                var image = Clipboard.GetImage();
                if (image is null)
                {
                    return;
                }

                Add(new ClipboardEntry(
                    Guid.NewGuid().ToString("N"),
                    "Bild",
                    $"Bild · {image.PixelWidth}×{image.PixelHeight}",
                    "",
                    DateTime.Now,
                    "Bild"));
                return;
            }

            if (!data.GetDataPresent(DataFormats.UnicodeText))
            {
                return;
            }

            var text = Clipboard.GetText(TextDataFormat.UnicodeText);
            if (string.IsNullOrWhiteSpace(text))
            {
                return;
            }

            text = text.Trim();
            if (text.Length > MaxTextLength)
            {
                text = text[..MaxTextLength];
            }

            var link = text.StartsWith("http://", StringComparison.OrdinalIgnoreCase)
                       || text.StartsWith("https://", StringComparison.OrdinalIgnoreCase);
            Add(new ClipboardEntry(
                Guid.NewGuid().ToString("N"),
                link ? "Link" : "Text",
                link ? text : FirstLine(text),
                text,
                DateTime.Now,
                text.Length > 120 ? text[..120] + " …" : text));
        }
        catch (Exception)
        {
            // Zwischenablage gesperrt oder Format nicht lesbar – einfach ignorieren.
        }
    }

    private void Add(ClipboardEntry entry)
    {
        lock (_gate)
        {
            if (_entries.Count > 0 && _entries[0].Title == entry.Title && _entries[0].Kind == entry.Kind)
            {
                return;
            }

            _entries.Insert(0, entry);
            if (_entries.Count > MaxEntries)
            {
                _entries.RemoveRange(MaxEntries, _entries.Count - MaxEntries);
            }
        }

        Changed?.Invoke();
    }

    private static string FirstLine(string text)
    {
        var index = text.IndexOfAny(new[] { '\r', '\n' });
        var line = index > 0 ? text[..index] : text;
        return line.Length > 80 ? line[..80] + " …" : line;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool AddClipboardFormatListener(IntPtr hwnd);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool RemoveClipboardFormatListener(IntPtr hwnd);

    public void Dispose() => Disable();
}
