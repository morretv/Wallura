namespace Wallura.Core.Layout;

/// <summary>Rechteck in physischen Bildschirmpixeln (Ursprung oben links).</summary>
public readonly record struct Rect(double X, double Y, double Width, double Height)
{
    public double Right => X + Width;
    public double Bottom => Y + Height;
    public bool IsEmpty => Width <= 0 || Height <= 0;

    public static Rect FromLtrb(double left, double top, double right, double bottom)
        => new(left, top, Math.Max(0, right - left), Math.Max(0, bottom - top));

    public bool Contains(Rect other, double tolerance = 0.001)
        => other.X >= X - tolerance && other.Y >= Y - tolerance
           && other.Right <= Right + tolerance && other.Bottom <= Bottom + tolerance;

    public bool IntersectsWith(Rect other)
        => other.X < Right && X < other.Right && other.Y < Bottom && Y < other.Bottom;

    public Rect Inflate(double dx, double dy)
        => new(X - dx, Y - dy, Math.Max(0, Width + 2 * dx), Math.Max(0, Height + 2 * dy));

    public override string ToString()
        => FormattableString.Invariant($"{X:0.#},{Y:0.#} {Width:0.#}x{Height:0.#}");
}

/// <summary>Breite und Höhe eines Overlay-Elements.</summary>
public readonly record struct Size(double Width, double Height);

public static class Geometry
{
    /// <summary>Schnittfläche zweier Rechtecke (0, wenn sie sich nicht schneiden).</summary>
    public static double IntersectionArea(Rect a, Rect b)
    {
        var w = Math.Min(a.Right, b.Right) - Math.Max(a.X, b.X);
        var h = Math.Min(a.Bottom, b.Bottom) - Math.Max(a.Y, b.Y);
        return w <= 0 || h <= 0 ? 0 : w * h;
    }
}
