package de.wallura.app;

import android.content.ComponentCallbacks2;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RadialGradient;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;
import android.util.LruCache;
import android.view.View;

import java.util.Random;

/**
 * Gerendertes Glas – dasselbe Material wie am PC ({@code wallura_theme.material}).
 *
 * <p>Tiefer Farbverlauf, Frost von oben, zwei weiche Lichtblobs (Akzent und Violett),
 * feine Körnung, Vignette, Höhenlicht und eine gebrochene Kante. Am PC wird das mit
 * Pillow gemalt; hier zeichnet es der Canvas einmal in ein Bitmap, das danach als
 * Hintergrund eines beliebigen Views dient. Kein renderscript, keine Bibliothek,
 * kein Acrylic – nur Pfade, Verläufe und ein Hauch Rauschen.</p>
 */
final class Glass {

    // Farben wie in wallura_theme.py
    static final int ACCENT = 0xFF5CC8FF;
    static final int ACCENT_SOFT = 0xFF3478A0;
    static final int VIOLET = 0xFF9674FF;
    static final int TEXT = 0xFFF3F5F9;
    static final int MUTED = 0xFF98A3B5;
    static final int DIM = 0xFF6E7888;
    static final int OK = 0xFF7EF0C0;
    static final int WARN = 0xFFF5BF3F;
    static final int BAD = 0xFFFF6F7E;

    static final int CHIP = 0xFF1A2130;
    static final int CHIP_HOVER = 0xFF232C3E;
    static final int CHIP_ACTIVE = 0xFF12344A;
    static final int BORDER = 0xFF2C374A;
    static final int BORDER_ACTIVE = 0xFF3E7FA8;

    static final String PANEL = "panel";
    static final String BAR = "bar";
    static final String PILL = "pill";

    // 6 MB statt 18 MB: genug für Pille, Panel und Karten, spart aber deutlich RAM.
    private static final int CACHE_BYTES = 6 * 1024 * 1024;
    private static final LruCache<String, Bitmap> CACHE = new LruCache<String, Bitmap>(CACHE_BYTES) {
        @Override
        protected int sizeOf(String key, Bitmap value) {
            return value.getByteCount();
        }
    };

    private static Bitmap noise;

    private Glass() {
    }

    static int withAlpha(int color, int alpha) {
        return (color & 0x00FFFFFF) | ((alpha & 0xFF) << 24);
    }

    /** Bei Speicherdruck den Glas-Cache verkleinern oder leeren. */
    static void trimMemory(int level) {
        int max = CACHE.maxSize();
        if (level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN) {
            CACHE.evictAll();
        } else if (level >= ComponentCallbacks2.TRIM_MEMORY_MODERATE) {
            CACHE.trimToSize(max / 3);
        } else if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) {
            CACHE.trimToSize(max / 2);
        }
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

    /** Hintergrund für einen View (Pille, Leiste, Karte). */
    static Drawable background(Context c, String variant, float radiusDp) {
        return new GlassDrawable(c, variant, radiusDp);
    }

    static void apply(View view, String variant, float radiusDp) {
        if (view != null) {
            view.setBackground(background(view.getContext(), variant, radiusDp));
        }
    }

    /**
     * Rendert das Glas in ein Bitmap. ``variant``: panel (ruhig, tief), bar
     * (Leiste, etwas heller) oder pill (Insel, stärkerer Akzent).
     */
    static Bitmap render(int width, int height, int radiusPx, String variant) {
        int w = Math.max(8, width);
        int h = Math.max(8, height);
        int r = Math.max(1, Math.min(radiusPx, Math.min(w, h) / 2));

        // Große Flächen in kleinerer Auflösung rendern und hochskalieren: Glas ist
        // weich, das spart Speicher und Zeit, ohne sichtbar zu verlieren.
        float scale = Math.min(1f, 640f / Math.max(w, h));
        int bw = Math.max(8, Math.round(w * scale));
        int bh = Math.max(8, Math.round(h * scale));
        int br = Math.max(1, Math.round(r * scale));

        String key = variant + ":" + bw + "x" + bh + ":" + br;
        Bitmap cached = CACHE.get(key);
        if (cached != null) {
            return cached;
        }

        int top, bottom;
        if (BAR.equals(variant)) {
            top = 0xFF202837;
            bottom = 0xFF0C0F16;
        } else if (PILL.equals(variant)) {
            top = 0xFF283142;
            bottom = 0xFF10141D;
        } else {
            top = 0xFF232B3C;
            bottom = 0xFF0B0E15;
        }

        Bitmap out = Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(out);
        Path round = new Path();
        round.addRoundRect(new RectF(0, 0, bw, bh), br, br, Path.Direction.CW);

        canvas.save();
        canvas.clipPath(round);

        // 1) Grundverlauf (weich ein- und auslaufend wie am PC).
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        for (int y = 0; y < bh; y++) {
            float t = bh <= 1 ? 0f : y / (float) (bh - 1);
            t = t * t * (3f - 2f * t);
            paint.setColor(mix(top, bottom, t));
            canvas.drawRect(0, y, bw, y + 1, paint);
        }

        // 2) Frost: von oben einfallendes Streulicht.
        paint.setShader(new LinearGradient(0, 0, 0, bh * 0.58f,
                0x24FFFFFF, 0x00FFFFFF, Shader.TileMode.CLAMP));
        canvas.drawRect(0, 0, bw, bh * 0.58f, paint);
        paint.setShader(null);

        // 3) Zwei Lichtblobs + eine kühle Mitte.
        blob(canvas, bw * 0.16f, -bh * 0.05f, Math.max(bw, bh) * 0.66f,
                ACCENT, PILL.equals(variant) ? 70 : 50);
        blob(canvas, bw * 0.94f, bh * 1.04f, Math.max(bw, bh) * 0.56f, VIOLET, 34);
        blob(canvas, bw * 0.50f, bh * 0.42f, Math.max(bw, bh) * 0.46f, 0xFF283C5A, 30);

        // 4) Zwei weiche Lichtbahnen wie eine Spiegelung.
        Paint streak = new Paint(Paint.ANTI_ALIAS_FLAG);
        streak.setColor(0x12A0D2FF);
        Path p1 = new Path();
        p1.moveTo(-bw * 0.1f, bh * 0.02f);
        p1.lineTo(bw * 0.55f, -bh * 0.25f);
        p1.lineTo(bw * 0.78f, bh * 0.10f);
        p1.lineTo(bw * 0.05f, bh * 0.55f);
        p1.close();
        canvas.drawPath(p1, streak);
        streak.setColor(0x0EFFFFFF);
        Path p2 = new Path();
        p2.moveTo(bw * 0.62f, -bh * 0.1f);
        p2.lineTo(bw * 1.1f, bh * 0.35f);
        p2.lineTo(bw * 0.72f, bh * 0.42f);
        p2.lineTo(bw * 0.38f, bh * 0.02f);
        p2.close();
        canvas.drawPath(p2, streak);

        // 5) Vignette unten hält den Blick in der Mitte.
        paint.setShader(new LinearGradient(0, bh * 0.62f, 0, bh,
                0x00000000, 0x33000000, Shader.TileMode.CLAMP));
        canvas.drawRect(0, bh * 0.62f, bw, bh, paint);
        paint.setShader(null);

        // 6) Feines Korn.
        paint.setShader(new BitmapShader(noise(), Shader.TileMode.REPEAT,
                Shader.TileMode.REPEAT));
        paint.setAlpha(9);
        canvas.drawRect(0, 0, bw, bh, paint);
        paint.setShader(null);
        paint.setAlpha(255);

        // 7) Innenliegender Schatten unten (Tiefe ohne Schlagschatten).
        paint.setShader(new LinearGradient(0, bh - Math.max(3, bh * 0.05f), 0, bh,
                0x00000000, 0x54000000, Shader.TileMode.CLAMP));
        canvas.drawRect(0, bh - Math.max(3, bh * 0.05f), bw, bh, paint);
        paint.setShader(null);

        // 8) Höhenlicht oben (bricht die Kante).
        Paint light = new Paint(Paint.ANTI_ALIAS_FLAG);
        light.setColor(0x2EFFFFFF);
        canvas.drawRoundRect(new RectF(br * 0.5f, 1, bw - br * 0.5f, 2.4f), 1.2f, 1.2f, light);
        light.setColor(0x14FFFFFF);
        canvas.drawRoundRect(new RectF(br * 0.7f, 3, bw - br * 0.7f, 4.6f), 1f, 1f, light);

        canvas.restore();

        // 9) Gebrochene Kante: außen dunkel, innen zwei feine Lichter.
        Paint edge = new Paint(Paint.ANTI_ALIAS_FLAG);
        edge.setStyle(Paint.Style.STROKE);
        edge.setStrokeWidth(Math.max(1f, scale * 2f));
        edge.setColor(0x78000000);
        canvas.drawRoundRect(new RectF(0, 0, bw, bh), br, br, edge);
        edge.setStrokeWidth(Math.max(1f, scale));
        edge.setColor(0x2BFFFFFF);
        canvas.drawRoundRect(new RectF(0.5f, 0.5f, bw - 0.5f, bh - 0.5f),
                Math.max(1, br - 0.5f), Math.max(1, br - 0.5f), edge);
        edge.setColor(0x12FFFFFF);
        canvas.drawRoundRect(new RectF(1.5f, 1.5f, bw - 1.5f, bh - 1.5f),
                Math.max(1, br - 1.5f), Math.max(1, br - 1.5f), edge);
        edge.setColor(0x148CBEED);
        canvas.drawRoundRect(new RectF(2.5f, 2.5f, bw - 2.5f, bh - 2.5f),
                Math.max(1, br - 2.5f), Math.max(1, br - 2.5f), edge);

        CACHE.put(key, out);
        return out;
    }

    private static void blob(Canvas canvas, float cx, float cy, float radius,
                             int color, int alpha) {
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setShader(new RadialGradient(cx, cy, Math.max(1f, radius),
                withAlpha(color, alpha), withAlpha(color, 0), Shader.TileMode.CLAMP));
        canvas.drawCircle(cx, cy, Math.max(1f, radius), paint);
    }

    private static Bitmap noise() {
        if (noise != null) {
            return noise;
        }
        int size = 128;
        int[] pixels = new int[size * size];
        Random random = new Random(7);
        for (int i = 0; i < pixels.length; i++) {
            int v = 90 + random.nextInt(120);
            pixels[i] = Color.rgb(v, v, v);
        }
        noise = Bitmap.createBitmap(pixels, size, size, Bitmap.Config.ARGB_8888);
        return noise;
    }

    /** Zeichnet das Glas passend zur aktuellen View-Größe. */
    private static final class GlassDrawable extends Drawable {
        private final Context context;
        private final String variant;
        private final float radiusDp;
        private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.DITHER_FLAG);
        private Bitmap bitmap;
        private int width;
        private int height;

        GlassDrawable(Context context, String variant, float radiusDp) {
            this.context = context;
            this.variant = variant == null ? PANEL : variant;
            this.radiusDp = radiusDp;
        }

        @Override
        public void draw(Canvas canvas) {
            Rect bounds = getBounds();
            if (bounds.width() <= 0 || bounds.height() <= 0) {
                return;
            }
            if (bitmap == null || width != bounds.width() || height != bounds.height()) {
                width = bounds.width();
                height = bounds.height();
                int radiusPx = Math.round(Ui.dp(context, radiusDp));
                bitmap = Glass.render(width, height, radiusPx, variant);
            }
            canvas.drawBitmap(bitmap, null, bounds, paint);
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
            invalidateSelf();
        }

        @Override
        public void setColorFilter(android.graphics.ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
            invalidateSelf();
        }

        @Override
        public int getOpacity() {
            return android.graphics.PixelFormat.TRANSLUCENT;
        }
    }
}
