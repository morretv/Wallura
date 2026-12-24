package de.wallura.app;

import android.content.Context;
import android.graphics.Color;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.view.View;

/**
 * Flache Flächen wie am PC: dunkle Füllung, klare Kante, ein Radius.
 * Früher wurde hier Glas mit Verläufen, Lichtblobs und Körnung gerendert;
 * das kostete RAM (Bitmap-Cache) und wirkte unruhig. Jetzt sind es einfache
 * Formen – kein Cache, kein Bitmap, kein Verlauf.
 */
final class Glass {

    static final int ACCENT = 0xFF5CC8FF;
    static final int ACCENT_SOFT = 0xFF2D7D9D;
    static final int VIOLET = 0xFF5CC8FF;
    static final int TEXT = 0xFFF3F5F9;
    static final int TEXT_SOFT = 0xFFD5DBE5;
    static final int MUTED = 0xFF8D96A8;
    static final int DIM = 0xFF667083;
    static final int OK = 0xFF7EF0C0;
    static final int WARN = 0xFFF0B84A;
    static final int BAD = 0xFFFF8489;

    static final int CHIP = 0xFF191C24;
    static final int CHIP_HOVER = 0xFF20242E;
    static final int CHIP_ACTIVE = 0xFF15303F;
    static final int BORDER = 0xFF262B36;
    static final int BORDER_ACTIVE = 0xFF2D7D9D;

    static final int SURFACE = 0xFF111319;
    static final int SURFACE_2 = 0xFF191C24;

    static final String PANEL = "panel";
    static final String BAR = "bar";
    static final String PILL = "pill";

    private Glass() {
    }

    static int withAlpha(int color, int alpha) {
        return (color & 0x00FFFFFF) | ((alpha & 0xFF) << 24);
    }

    /** Kein Bitmap-Cache mehr – nur noch ein Platzhalter für Aufrufer. */
    static void trimMemory(int level) {
    }

    static int mix(int a, int b, float t) {
        t = Math.max(0f, Math.min(1f, t));
        int ar = Color.red(a), ag = Color.green(a), ab = Color.blue(a);
        int br = Color.red(b), bg = Color.green(b), bb = Color.blue(b);
        return Color.rgb(
                (int) (ar + (br - ar) * t),
                (int) (ag + (bg - ag) * t),
                (int) (ab + (bb - ab) * t));
    }

    /** Hintergrund für Panel, Leiste oder Pille: flache Fläche mit 1-dp-Rahmen. */
    static Drawable background(Context c, String variant, float radiusDp) {
        GradientDrawable shape = new GradientDrawable();
        shape.setShape(GradientDrawable.RECTANGLE);
        shape.setColor(PILL.equals(variant) ? SURFACE_2 : SURFACE);
        shape.setCornerRadius(Ui.dp(c, radiusDp));
        shape.setStroke(Math.max(1, Ui.dp(c, 1)), BORDER);
        return shape;
    }

    static void apply(View view, String variant, float radiusDp) {
        if (view != null) {
            view.setBackground(background(view.getContext(), variant, radiusDp));
        }
    }
}
