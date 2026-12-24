package de.wallura.app;

import android.content.ComponentCallbacks2;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.MediaMetadataRetriever;
import android.os.Handler;
import android.os.Looper;
import android.util.LruCache;
import android.widget.ImageView;

import java.io.File;
import java.io.FileOutputStream;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;

/**
 * Vorschaubild einer Videokarte (erstes Bild, als JPEG gecacht).
 *
 * <p>Speicherfreundlich: Bilder werden auf 320 px Breite heruntergerechnet
 * (vorher volle Auflösung), nur klein dekodiert (RGB_565) und in einem
 * begrenzten Speicher-Cache gehalten. Bei Speicherdruck wird der Cache
 * geleert – die JPEG-Dateien im Cache-Ordner bleiben erhalten.</p>
 */
final class Thumbs {

    /** Zielbreite der Vorschaubilder in Pixeln. */
    private static final int TARGET_W = 320;
    /** Höchstens 6 MB Bitmaps im Arbeitsspeicher. */
    private static final int MEM_BYTES = 6 * 1024 * 1024;

    private static final LruCache<String, Bitmap> MEM =
            new LruCache<String, Bitmap>(MEM_BYTES) {
                @Override
                protected int sizeOf(String key, Bitmap value) {
                    return value == null ? 0 : value.getByteCount();
                }
            };

    /** Läuft gerade ein Ladevorgang für denselben Schlüssel? */
    private static final Set<String> LOADING =
            Collections.synchronizedSet(new HashSet<String>());

    private Thumbs() {
    }

    private static File cacheFile(Context c, File video) {
        File dir = new File(c.getCacheDir(), "thumbs");
        if (!dir.isDirectory()) {
            dir.mkdirs();
        }
        return new File(dir, video.getName().replaceAll("[^A-Za-z0-9._-]", "_") + ".jpg");
    }

    static void load(final Context c, final File video, final ImageView target) {
        if (c == null || video == null || target == null) {
            return;
        }
        final String path = video.getAbsolutePath();
        final String key = path + "@" + video.lastModified();
        target.setTag(key);

        Bitmap cached = MEM.get(key);
        if (cached != null && !cached.isRecycled()) {
            target.setImageBitmap(cached);
            return;
        }

        final File cachedFile = cacheFile(c, video);
        if (cachedFile.isFile()) {
            Bitmap disk = decodeCached(cachedFile);
            if (disk != null) {
                MEM.put(key, disk);
                target.setImageBitmap(disk);
                return;
            }
            cachedFile.delete();
        }

        target.setImageDrawable(null);
        if (!LOADING.add(key)) {
            return;
        }

        final Handler main = new Handler(Looper.getMainLooper());
        new Thread(() -> {
            Bitmap small = null;
            MediaMetadataRetriever retriever = new MediaMetadataRetriever();
            try {
                retriever.setDataSource(path);
                Bitmap frame = retriever.getFrameAtTime(
                        1000000L, MediaMetadataRetriever.OPTION_CLOSEST_SYNC);
                if (frame != null) {
                    small = scaleDown(frame, TARGET_W);
                    if (small != frame) {
                        frame.recycle();
                    }
                }
            } catch (Exception ignored) {
            } finally {
                try {
                    retriever.release();
                } catch (Exception ignored) {
                }
                LOADING.remove(key);
            }
            if (small == null) {
                return;
            }
            try (FileOutputStream out = new FileOutputStream(cachedFile)) {
                small.compress(Bitmap.CompressFormat.JPEG, 82, out);
            } catch (Exception ignored) {
            }
            final Bitmap result = small;
            main.post(() -> {
                if (result.isRecycled()) {
                    return;
                }
                MEM.put(key, result);
                if (key.equals(target.getTag())) {
                    target.setImageBitmap(result);
                }
            });
        }, "wallura-thumb").start();
    }

    private static Bitmap scaleDown(Bitmap src, int targetW) {
        int w = src.getWidth();
        int h = src.getHeight();
        if (w <= 0 || h <= 0 || w <= targetW) {
            return src;
        }
        int outH = Math.max(1, Math.round(h * (targetW / (float) w)));
        return Bitmap.createScaledBitmap(src, targetW, outH, true);
    }

    /** Gespeichertes JPEG klein dekodieren (RGB_565 = halber Speicher). */
    private static Bitmap decodeCached(File file) {
        try {
            BitmapFactory.Options bounds = new BitmapFactory.Options();
            bounds.inJustDecodeBounds = true;
            BitmapFactory.decodeFile(file.getAbsolutePath(), bounds);
            int w = bounds.outWidth;
            if (w <= 0) {
                return null;
            }
            int sample = 1;
            while (w / (sample * 2) >= TARGET_W) {
                sample *= 2;
            }
            BitmapFactory.Options opts = new BitmapFactory.Options();
            opts.inSampleSize = sample;
            opts.inPreferredConfig = Bitmap.Config.RGB_565;
            return BitmapFactory.decodeFile(file.getAbsolutePath(), opts);
        } catch (Exception e) {
            return null;
        }
    }

    static void remove(Context c, File video) {
        cacheFile(c, video).delete();
        String prefix = video.getAbsolutePath() + "@";
        for (String key : MEM.snapshot().keySet()) {
            if (key.startsWith(prefix)) {
                MEM.remove(key);
            }
        }
    }

    /** Alle gespeicherten Vorschaubilder verwerfen – sie werden beim nächsten Anzeigen neu erzeugt. */
    static void clear(Context c) {
        MEM.evictAll();
        File dir = new File(c.getCacheDir(), "thumbs");
        File[] files = dir.listFiles();
        if (files != null) {
            for (File f : files) {
                f.delete();
            }
        }
    }

    /** Speicher-Cache bei Speicherdruck verkleinern bzw. leeren. */
    static void trimMemory(int level) {
        int max = MEM.maxSize();
        if (level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN) {
            MEM.evictAll();
        } else if (level >= ComponentCallbacks2.TRIM_MEMORY_MODERATE) {
            MEM.trimToSize(max / 3);
        } else if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) {
            MEM.trimToSize(max / 2);
        }
    }
}
