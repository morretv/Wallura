package de.wallura.app;

import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
import android.net.Uri;
import android.os.Build;

import java.io.InputStream;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * Eigene Symbole für jede App auf dem Handy.
 *
 * Android erlaubt keiner App, das Symbol einer anderen App zu ersetzen. Der
 * vorgesehene Weg sind angeheftete Verknüpfungen: Wallura legt für die gewählte
 * App eine Verknüpfung mit deinem Bild auf den Startbildschirm, die die App startet.
 */
final class IconWorkshop {

    /** Eine startbare App auf dem Handy. */
    static final class AppEntry {
        final String label;
        final String pkg;

        AppEntry(String label, String pkg) {
            this.label = label;
            this.pkg = pkg;
        }
    }

    private IconWorkshop() {
    }

    /** Alle Apps mit Start-Symbol (ohne Wallura selbst), alphabetisch. */
    static List<AppEntry> apps(Context c) {
        List<AppEntry> out = new ArrayList<>();
        try {
            PackageManager pm = c.getPackageManager();
            Intent launcher = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
            List<ResolveInfo> found = pm.queryIntentActivities(launcher, 0);
            Set<String> seen = new HashSet<>();
            for (ResolveInfo info : found) {
                if (info == null || info.activityInfo == null) {
                    continue;
                }
                String pkg = info.activityInfo.packageName;
                if (pkg == null || pkg.equals(c.getPackageName()) || !seen.add(pkg)) {
                    continue;
                }
                CharSequence label = info.loadLabel(pm);
                out.add(new AppEntry(label == null || label.length() == 0 ? pkg : label.toString(), pkg));
            }
            out.sort((a, b) -> a.label.compareToIgnoreCase(b.label));
        } catch (Exception ignored) {
        }
        return out;
    }

    /** Start-Intent einer App oder null, wenn sie nicht startbar ist. */
    static Intent launch(Context c, String pkg) {
        try {
            Intent intent = c.getPackageManager().getLaunchIntentForPackage(pkg);
            if (intent == null) {
                intent = new Intent(Intent.ACTION_MAIN)
                        .addCategory(Intent.CATEGORY_LAUNCHER)
                        .setPackage(pkg);
            }
            return intent;
        } catch (Exception e) {
            return null;
        }
    }

    /** Kann dieser Startbildschirm Verknüpfungen anheften? */
    static boolean canPin(Context c) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return false;
        }
        try {
            ShortcutManager manager = c.getSystemService(ShortcutManager.class);
            return manager != null && manager.isRequestPinShortcutSupported();
        } catch (Exception e) {
            return false;
        }
    }

    /** Verknüpfung mit eigenem Bild anheften. -> true, wenn der Startbildschirm gefragt wurde. */
    static boolean pin(Context c, String pkg, String label, Bitmap icon) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O || icon == null) {
            return false;
        }
        try {
            ShortcutManager manager = c.getSystemService(ShortcutManager.class);
            if (manager == null || !manager.isRequestPinShortcutSupported()) {
                return false;
            }
            Intent launch = launch(c, pkg);
            if (launch == null) {
                return false;
            }
            String text = label == null || label.trim().isEmpty() ? pkg : label.trim();
            ShortcutInfo info = new ShortcutInfo.Builder(c, pkg + "-" + System.currentTimeMillis())
                    .setShortLabel(text.length() > 40 ? text.substring(0, 40) : text)
                    .setLongLabel(text)
                    .setIcon(android.graphics.drawable.Icon.createWithBitmap(icon))
                    .setIntent(launch)
                    .build();
            return manager.requestPinShortcut(info, null);
        } catch (Exception e) {
            return false;
        }
    }

    /**
     * Gewähltes Bild einlesen: auf die nötige Größe verkleinern, mittig quadratisch
     * zuschneiden und abrunden – so sieht es wie ein App-Symbol aus.
     */
    static Bitmap load(Context c, Uri uri, int size) throws Exception {
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        try (InputStream in = c.getContentResolver().openInputStream(uri)) {
            BitmapFactory.decodeStream(in, null, bounds);
        }
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) {
            throw new IllegalStateException("Bild nicht lesbar");
        }
        int sample = 1;
        while (bounds.outWidth / (sample * 2) >= size && bounds.outHeight / (sample * 2) >= size) {
            sample *= 2;
        }
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inSampleSize = sample;
        Bitmap decoded;
        try (InputStream in = c.getContentResolver().openInputStream(uri)) {
            decoded = BitmapFactory.decodeStream(in, null, opts);
        }
        if (decoded == null) {
            throw new IllegalStateException("Bild nicht lesbar");
        }
        Bitmap out = rounded(decoded, size);
        if (out != decoded) {
            decoded.recycle();
        }
        return out;
    }

    /** Mittig quadratisch zuschneiden, auf size skalieren und mit runden Ecken zeichnen. */
    private static Bitmap rounded(Bitmap src, int size) {
        Bitmap out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(out);
        float width = src.getWidth();
        float height = src.getHeight();
        float side = Math.min(width, height);
        float scale = size / side;
        BitmapShader shader = new BitmapShader(src, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
        Matrix matrix = new Matrix();
        matrix.setScale(scale, scale);
        matrix.postTranslate(-(width - side) / 2f * scale, -(height - side) / 2f * scale);
        shader.setLocalMatrix(matrix);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setShader(shader);
        float radius = size * 0.28f;
        canvas.drawRoundRect(new RectF(0, 0, size, size), radius, radius, paint);
        return out;
    }
}
