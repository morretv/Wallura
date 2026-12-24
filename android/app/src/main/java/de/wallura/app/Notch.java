package de.wallura.app;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.DecelerateInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.util.Calendar;
import java.util.Locale;

/**
 * Die Notch-Insel vom PC – auf dem Handy.
 *
 * <p>Zugeklappt eine kleine Glas-Pille mit Uhrzeit und laufendem Wallpaper. Ein
 * Tippen klappt das Panel mit vier Tabs auf: <b>Musik</b> (Cover, Titel,
 * Steuerung, Lautstärke), <b>Widgets</b> (Akku, Ping, Uhr, Bibliothek),
 * <b>Schnellzugriff</b> (Systemseiten und Aktionen) und <b>Info</b>.</p>
 *
 * <p>Alles sitzt auf demselben gerenderten Glas wie am Desktop
 * ({@link Glass}), in denselben Farben und mit denselben Radien.</p>
 */
final class Notch {

    private static final String[] TABS = {"musik", "widgets", "links", "info"};
    private static final String[] LABELS = {"Musik", "Widgets", "Schnellzugriff", "Info"};

    private static final String[] DAYS = {"Montag", "Dienstag", "Mittwoch", "Donnerstag",
            "Freitag", "Samstag", "Sonntag"};
    private static final String[] MONTHS = {"Januar", "Februar", "März", "April", "Mai",
            "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"};

    private final MainActivity act;
    private final FrameLayout host;
    private final View scrim;
    private final TextView dockTitle;
    private final ImageView dockCover;

    private final LinearLayout pill;
    private final TextView pillTime;
    private final TextView pillTitle;

    private final LinearLayout panel;
    private final TextView bigClock;
    private final TextView bigDate;
    private final LinearLayout tabRow;
    private final FrameLayout body;
    private final ScrollView bodyScroll;
    private final int maxBodyHeight;
    private final TextView[] tabChips = new TextView[TABS.length];

    private final Handler handler = new Handler(Looper.getMainLooper());

    private String tab = "musik";
    private boolean expanded;
    private boolean destroyed;

    private int pingMs = -1;
    private boolean pingBusy;
    private long lastPingAt;

    private String coverPath;
    private TextView musicTitle;
    private TextView musicSub;
    private ImageView musicCover;
    private TextView pauseGlyph;
    private TextView batteryValue;
    private TextView batterySub;
    private LinearLayout batteryBar;
    private TextView pingValue;
    private TextView pingSub;
    private TextView clockValue;
    private TextView clockSub;
    private TextView countValue;
    private TextView countSub;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (destroyed || act.isFinishing()) {
                return;
            }
            updateClocks();
            if (expanded) {
                if ("widgets".equals(tab)) {
                    updateWidgets();
                    if (!pingBusy && System.currentTimeMillis() - lastPingAt > 6000) {
                        measurePing();
                    }
                } else if ("musik".equals(tab)) {
                    updateMusic();
                }
            }
            // Zugeklappt reicht ein langsamer Takt – spart CPU und Akku.
            handler.postDelayed(this, expanded ? 5000 : 20000);
        }
    };

    Notch(MainActivity act, FrameLayout host, View scrim, TextView dockTitle, ImageView dockCover) {
        this.act = act;
        this.host = host;
        this.scrim = scrim;
        this.dockTitle = dockTitle;
        this.dockCover = dockCover;

        if (dockCover != null) {
            dockCover.setClipToOutline(true);
        }
        if (scrim != null) {
            scrim.setOnClickListener(v -> collapse());
        }

        pillTime = text("", 14, Glass.TEXT, true);
        pillTitle = text("Wallura", 10.5f, Glass.MUTED, false);
        pillTitle.setSingleLine(true);
        pillTitle.setMaxWidth(Ui.dp(act, 150));
        pillTitle.setEllipsize(android.text.TextUtils.TruncateAt.END);

        LinearLayout pillRow = row();
        pillRow.setGravity(Gravity.CENTER_VERTICAL);
        pillRow.addView(pillTime);
        View dot = new View(act);
        LinearLayout.LayoutParams dotParams = new LinearLayout.LayoutParams(Ui.dp(act, 5), Ui.dp(act, 5));
        dotParams.leftMargin = Ui.dp(act, 9);
        dotParams.rightMargin = Ui.dp(act, 9);
        dot.setBackground(rounded(Glass.ACCENT, 99));
        pillRow.addView(dot, dotParams);
        pillRow.addView(pillTitle);

        TextView chevron = text("⌄", 12, Glass.MUTED, false);
        LinearLayout.LayoutParams chevronParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        chevronParams.leftMargin = Ui.dp(act, 8);
        pillRow.addView(chevron, chevronParams);

        pill = new LinearLayout(act);
        pill.setOrientation(LinearLayout.HORIZONTAL);
        pill.setGravity(Gravity.CENTER_VERTICAL);
        pill.setPadding(Ui.dp(act, 18), Ui.dp(act, 9), Ui.dp(act, 14), Ui.dp(act, 9));
        pill.addView(pillRow);
        Glass.apply(pill, Glass.PILL, 99);
        pill.setClickable(true);
        pill.setFocusable(true);
        pill.setOnClickListener(v -> expand());
        pill.setContentDescription("Wallura öffnen");
        FrameLayout.LayoutParams pillParams = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.CENTER_HORIZONTAL);
        host.addView(pill, pillParams);

        // ---------------------------------------------------------------- Panel
        bigClock = text("", 31, Glass.TEXT, true);
        bigDate = text("", 11.5f, Glass.MUTED, false);

        LinearLayout clockColumn = column();
        clockColumn.addView(bigClock);
        clockColumn.addView(bigDate);

        TextView close = text("✕", 15, Glass.MUTED, false);
        close.setGravity(Gravity.CENTER);
        close.setBackground(softChip(false, 18));
        close.setClickable(true);
        close.setContentDescription("Notch schließen");
        close.setOnClickListener(v -> collapse());
        FrameLayout.LayoutParams closeParams = new FrameLayout.LayoutParams(
                Ui.dp(act, 36), Ui.dp(act, 36));
        closeParams.gravity = Gravity.TOP | Gravity.RIGHT;
        FrameLayout closeBox = new FrameLayout(act);
        closeBox.addView(close, closeParams);

        LinearLayout header = row();
        header.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams clockParams = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        header.addView(clockColumn, clockParams);
        header.addView(closeBox, new LinearLayout.LayoutParams(
                Ui.dp(act, 36), Ui.dp(act, 36)));

        tabRow = row();
        LinearLayout.LayoutParams tabRowParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        tabRowParams.topMargin = Ui.dp(act, 12);

        body = new FrameLayout(act);
        maxBodyHeight = Math.min(Ui.dp(act, 330),
                Math.max(Ui.dp(act, 200), (int) (act.getResources()
                        .getDisplayMetrics().heightPixels * 0.55f)));
        bodyScroll = new ScrollView(act);
        bodyScroll.setFillViewport(false);
        bodyScroll.setVerticalScrollBarEnabled(false);
        bodyScroll.setClipToPadding(false);
        bodyScroll.addView(body, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        panel = new LinearLayout(act);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(Ui.dp(act, 20), Ui.dp(act, 18), Ui.dp(act, 20), Ui.dp(act, 18));
        panel.addView(header);
        panel.addView(tabRow, tabRowParams);
        LinearLayout.LayoutParams bodyParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, maxBodyHeight);
        bodyParams.topMargin = Ui.dp(act, 12);
        panel.addView(bodyScroll, bodyParams);
        Glass.apply(panel, Glass.PANEL, 28);
        panel.setVisibility(View.GONE);
        FrameLayout.LayoutParams panelParams = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP);
        host.addView(panel, panelParams);

        buildTabs();
        setTab(tab);
        refresh();
    }

    // ------------------------------------------------------------------ Zustand

    boolean isExpanded() {
        return expanded;
    }

    void expand() {
        if (expanded) {
            return;
        }
        expanded = true;
        pill.setVisibility(View.GONE);
        panel.setVisibility(View.VISIBLE);
        panel.setAlpha(0f);
        panel.setTranslationY(-Ui.dp(act, 10));
        panel.animate().alpha(1f).translationY(0f).setDuration(180)
                .setInterpolator(new DecelerateInterpolator()).start();
        if (scrim != null) {
            scrim.setVisibility(View.VISIBLE);
            scrim.setAlpha(0f);
            scrim.animate().alpha(1f).setDuration(180).start();
        }
        setTab(tab);
        handler.removeCallbacks(tick);
        handler.post(tick);
    }

    void collapse() {
        if (!expanded) {
            return;
        }
        expanded = false;
        if (scrim != null) {
            scrim.animate().alpha(0f).setDuration(140).withEndAction(() -> {
                if (!expanded) {
                    scrim.setVisibility(View.GONE);
                }
            }).start();
        }
        panel.animate().alpha(0f).translationY(-Ui.dp(act, 8)).setDuration(140)
                .withEndAction(() -> {
                    if (!expanded) {
                        panel.setVisibility(View.GONE);
                    }
                }).start();
        pill.setVisibility(View.VISIBLE);
        pill.setAlpha(0f);
        pill.animate().alpha(1f).setDuration(160).start();
    }

    void destroy() {
        destroyed = true;
        handler.removeCallbacks(tick);
    }

    /** App ist in den Hintergrund gegangen: Uhr-Takt und Ping-Ruhe. */
    void pause() {
        handler.removeCallbacks(tick);
    }

    /** App ist wieder sichtbar. */
    void resume() {
        if (destroyed) {
            return;
        }
        handler.removeCallbacks(tick);
        handler.post(tick);
    }

    /** Nach jeder Änderung an Bibliothek/Wiedergabe aufrufen. */
    void refresh() {
        updateClocks();
        File active = Library.activeFile(act);
        String name = active == null ? "Wallura" : Library.displayName(act, active);
        pillTitle.setText(name);
        if (dockTitle != null) {
            dockTitle.setText(active == null ? "Kein Wallpaper gewählt" : name);
        }
        if (dockCover != null && active != null) {
            String path = active.getAbsolutePath();
            if (!path.equals(coverPath)) {
                coverPath = path;
                Thumbs.load(act, active, dockCover);
            }
        }
        if (expanded) {
            if ("musik".equals(tab)) {
                updateMusic();
            } else if ("widgets".equals(tab)) {
                updateWidgets();
            } else if ("info".equals(tab)) {
                setTab("info");
            }
        }
    }

    private void updateClocks() {
        Calendar now = Calendar.getInstance();
        String time = timeLine(now);
        String date = dateLine(now);
        pillTime.setText(time);
        bigClock.setText(time);
        bigDate.setText(date);
        if (clockValue != null) {
            clockValue.setText(time);
            clockSub.setText(date);
        }
    }

    private static String two(int value) {
        return value < 10 ? "0" + value : String.valueOf(value);
    }

    private static String timeLine(Calendar now) {
        return two(now.get(Calendar.HOUR_OF_DAY)) + ":" + two(now.get(Calendar.MINUTE));
    }

    /** Wochentag, Tag und Monat – ohne SimpleDateFormat (weniger Speichermüll). */
    private String dateLine(Calendar now) {
        int weekday = (now.get(Calendar.DAY_OF_WEEK) + 5) % 7;
        String month = MONTHS[Math.max(0, Math.min(11, now.get(Calendar.MONTH)))];
        return DAYS[Math.max(0, Math.min(6, weekday))] + ", "
                + now.get(Calendar.DAY_OF_MONTH) + ". " + month;
    }

    // ------------------------------------------------------------------ Tabs

    private void buildTabs() {
        for (int i = 0; i < TABS.length; i++) {
            final String key = TABS[i];
            TextView chip = text(LABELS[i], 11.5f, Glass.MUTED, false);
            chip.setGravity(Gravity.CENTER);
            chip.setPadding(Ui.dp(act, 14), Ui.dp(act, 8), Ui.dp(act, 14), Ui.dp(act, 8));
            chip.setClickable(true);
            chip.setFocusable(true);
            chip.setOnClickListener(v -> setTab(key));
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            if (i > 0) {
                params.leftMargin = Ui.dp(act, 6);
            }
            tabRow.addView(chip, params);
            tabChips[i] = chip;
        }
    }

    private void setTab(String key) {
        tab = key;
        for (int i = 0; i < TABS.length; i++) {
            boolean active = TABS[i].equals(key);
            tabChips[i].setTextColor(active ? Glass.ACCENT : Glass.MUTED);
            tabChips[i].setTypeface(Typeface.create("sans-serif",
                    active ? Typeface.BOLD : Typeface.NORMAL));
            tabChips[i].setBackground(softChip(active, 99));
        }
        body.removeAllViews();
        musicTitle = null;
        musicSub = null;
        musicCover = null;
        pauseGlyph = null;
        batteryValue = null;
        batterySub = null;
        batteryBar = null;
        pingValue = null;
        pingSub = null;
        clockValue = null;
        clockSub = null;
        countValue = null;
        countSub = null;

        LinearLayout content = column();
        content.setPadding(0, Ui.dp(act, 2), 0, Ui.dp(act, 2));
        if ("widgets".equals(key)) {
            buildWidgets(content);
        } else if ("links".equals(key)) {
            buildLinks(content);
        } else if ("info".equals(key)) {
            buildInfo(content);
        } else {
            buildMusic(content);
        }
        body.addView(content, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        bodyScroll.post(this::fitBody);
    }

    /** Panelhöhe am Inhalt ausrichten: kurze Tabs lassen kein Glas leer stehen. */
    private void fitBody() {
        int contentHeight = body.getHeight();
        if (contentHeight <= 0) {
            return;
        }
        int height = Math.min(maxBodyHeight,
                Math.max(Ui.dp(act, 120), contentHeight));
        ViewGroup.LayoutParams params = bodyScroll.getLayoutParams();
        if (params.height != height) {
            params.height = height;
            bodyScroll.setLayoutParams(params);
        }
    }

    // ------------------------------------------------------------------ Musik

    private void buildMusic(LinearLayout root) {
        File active = Library.activeFile(act);

        LinearLayout head = row();
        head.setGravity(Gravity.CENTER_VERTICAL);

        musicCover = new ImageView(act);
        musicCover.setScaleType(ImageView.ScaleType.CENTER_CROP);
        musicCover.setBackground(rounded(0xFF1B2333, 18));
        musicCover.setClipToOutline(true);
        if (active != null) {
            Thumbs.load(act, active, musicCover);
        }
        head.addView(musicCover, new LinearLayout.LayoutParams(Ui.dp(act, 88), Ui.dp(act, 88)));

        LinearLayout column = column();
        LinearLayout.LayoutParams columnParams = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        columnParams.leftMargin = Ui.dp(act, 14);

        TextView label = text("JETZT LÄUFT", 8.5f, Glass.DIM, true);
        label.setLetterSpacing(0.14f);
        column.addView(label);

        musicTitle = text("", 17, Glass.TEXT, true);
        musicTitle.setMaxLines(2);
        musicTitle.setEllipsize(android.text.TextUtils.TruncateAt.END);
        LinearLayout.LayoutParams titleParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        titleParams.topMargin = Ui.dp(act, 2);
        column.addView(musicTitle, titleParams);

        musicSub = text("", 10.5f, Glass.ACCENT, false);
        musicSub.setMaxLines(2);
        LinearLayout.LayoutParams subParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        subParams.topMargin = Ui.dp(act, 4);
        column.addView(musicSub, subParams);

        head.addView(column, columnParams);
        root.addView(head);

        // Wellen-Fortschritt wie am Desktop (hier: Endlosschleife).
        LinearLayout wave = row();
        wave.setGravity(Gravity.BOTTOM);
        LinearLayout.LayoutParams waveParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, Ui.dp(act, 30));
        waveParams.topMargin = Ui.dp(act, 14);
        for (int i = 0; i < 34; i++) {
            View bar = new View(act);
            float amplitude = 0.28f + 0.72f * Math.abs((float) Math.sin(i * 0.61f));
            int height = Math.max(Ui.dp(act, 2), Math.round(Ui.dp(act, 30) * amplitude));
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, height, 1f);
            params.rightMargin = Ui.dp(act, 2);
            boolean lit = active != null && i < 30;
            bar.setBackground(rounded(lit
                    ? Glass.withAlpha(Glass.ACCENT, 150 + (i * 3) % 105)
                    : 0xFF33405A, 2));
            wave.addView(bar, params);
        }
        root.addView(wave, waveParams);

        LinearLayout controls = row();
        controls.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams controlParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        controlParams.topMargin = Ui.dp(act, 16);

        pauseGlyph = text(act.isPaused() ? "▶" : "⏸", 19, 0xFF06202E, true);
        pauseGlyph.setGravity(Gravity.CENTER);
        pauseGlyph.setBackground(act.getDrawable(R.drawable.bg_circle_accent));
        pauseGlyph.setClickable(true);
        pauseGlyph.setFocusable(true);
        pauseGlyph.setContentDescription("Pause");
        pauseGlyph.setOnClickListener(v -> {
            act.notchTogglePause();
            updateMusic();
        });
        controls.addView(pauseGlyph, new LinearLayout.LayoutParams(Ui.dp(act, 56), Ui.dp(act, 56)));

        TextView next = text("⏭  Nächstes", 12, Glass.TEXT, false);
        next.setGravity(Gravity.CENTER);
        next.setBackground(act.getDrawable(R.drawable.bg_btn_secondary));
        next.setClickable(true);
        LinearLayout.LayoutParams nextParams = new LinearLayout.LayoutParams(
                0, Ui.dp(act, 48), 1f);
        nextParams.leftMargin = Ui.dp(act, 8);
        next.setOnClickListener(v -> act.notchNext());
        controls.addView(next, nextParams);

        TextView stop = text("⏹", 15, Glass.MUTED, false);
        stop.setGravity(Gravity.CENTER);
        stop.setBackground(act.getDrawable(R.drawable.bg_btn_ghost));
        stop.setClickable(true);
        stop.setContentDescription("Stoppen");
        LinearLayout.LayoutParams stopParams = new LinearLayout.LayoutParams(
                Ui.dp(act, 48), Ui.dp(act, 48));
        stopParams.leftMargin = Ui.dp(act, 8);
        stop.setOnClickListener(v -> act.notchStop());
        controls.addView(stop, stopParams);

        root.addView(controls, controlParams);

        TextView hint = text("Steuert das Live-Wallpaper – auch wenn die App geschlossen ist.",
                9, Glass.DIM, false);
        hint.setLineSpacing(0, 1.15f);
        LinearLayout.LayoutParams hintParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        hintParams.topMargin = Ui.dp(act, 12);
        root.addView(hint, hintParams);

        updateMusic();
    }

    private void updateMusic() {
        if (musicTitle == null) {
            return;
        }
        File active = Library.activeFile(act);
        if (active == null) {
            musicTitle.setText("Kein Wallpaper gewählt");
            musicSub.setText("Füge ein Video hinzu – es läuft dann als Live-Wallpaper.");
            coverPath = null;
            if (pauseGlyph != null) {
                pauseGlyph.setText("▶");
            }
            return;
        }
        musicTitle.setText(Library.displayName(act, active));
        String size = String.format(Locale.GERMANY, "%.1f MB", active.length() / (1024.0 * 1024.0));
        String state = act.isPaused() ? "pausiert" : "läuft";
        musicSub.setText("Live-Wallpaper · " + size + " · " + state);
        if (pauseGlyph != null) {
            pauseGlyph.setText(act.isPaused() ? "▶" : "⏸");
            pauseGlyph.setContentDescription(act.isPaused() ? "Fortsetzen" : "Pause");
        }
        if (musicCover != null) {
            String path = active.getAbsolutePath();
            if (!path.equals(coverPath)) {
                coverPath = path;
                Thumbs.load(act, active, musicCover);
            }
        }
    }

    // ------------------------------------------------------------------ Widgets

    private void buildWidgets(LinearLayout root) {
        LinearLayout row1 = row();
        LinearLayout row2 = row();
        LinearLayout.LayoutParams rowParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rowParams.topMargin = Ui.dp(act, 6);

        int[] battery = batteryState();
        int percent = battery[0];

        Card batteryCard = card("AKKU");
        batteryValue = batteryCard.value;
        batterySub = batteryCard.sub;
        batteryBar = batteryCard.bar;
        batteryCard.value.setText(percent < 0 ? "–" : percent + " %");
        batteryCard.value.setTextColor(battery[1] == 1 ? Glass.OK : Glass.TEXT);
        batterySub.setText(percent < 0 ? "kein Akku erkannt"
                : battery[1] == 1 ? "wird geladen" : "im Akkubetrieb");
        batteryBar.setVisibility(percent < 0 ? View.GONE : View.VISIBLE);
        fillBar(batteryBar, percent);

        Card pingCard = card("PING");
        pingValue = pingCard.value;
        pingSub = pingCard.sub;
        pingCard.value.setText("–");
        pingCard.sub.setText("wird gemessen");
        measurePing();

        Card clockCard = card("UHRZEIT");
        clockValue = clockCard.value;
        clockSub = clockCard.sub;
        Calendar now = Calendar.getInstance();
        clockValue.setText(timeLine(now));
        clockSub.setText(dateLine(now));

        Card libraryCard = card("BIBLIOTHEK");
        countValue = libraryCard.value;
        countSub = libraryCard.sub;
        int total = Library.videos(act).size();
        countValue.setText(total + (total == 1 ? " Video" : " Videos"));
        float mb = Library.totalBytes(act) / (1024f * 1024f);
        countSub.setText(String.format(Locale.GERMANY, "%.1f MB", mb) + " · "
                + Library.favorites(act).size() + " Favoriten");

        addCard(row1, batteryCard.root);
        addCard(row1, pingCard.root);
        addCard(row2, clockCard.root);
        addCard(row2, libraryCard.root);

        root.addView(row1);
        root.addView(row2, rowParams);

        TextView hint = text("Dieselben Widgets wie auf dem Desktop – Akku, Ping, Uhr und Bibliothek.",
                9, Glass.DIM, false);
        hint.setLineSpacing(0, 1.15f);
        LinearLayout.LayoutParams hintParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        hintParams.topMargin = Ui.dp(act, 14);
        root.addView(hint, hintParams);
    }

    private void updateWidgets() {
        if (batteryValue == null) {
            return;
        }
        int[] battery = batteryState();
        int percent = battery[0];
        batteryValue.setText(percent < 0 ? "–" : percent + " %");
        batteryValue.setTextColor(battery[1] == 1 ? Glass.OK : Glass.TEXT);
        batterySub.setText(percent < 0 ? "kein Akku erkannt"
                : battery[1] == 1 ? "wird geladen" : "im Akkubetrieb");
        fillBar(batteryBar, percent);
        if (clockValue != null) {
            Calendar now = Calendar.getInstance();
            clockValue.setText(timeLine(now));
            clockSub.setText(dateLine(now));
        }
        if (countValue != null) {
            int total = Library.videos(act).size();
            countValue.setText(total + (total == 1 ? " Video" : " Videos"));
            float mb = Library.totalBytes(act) / (1024f * 1024f);
            countSub.setText(String.format(Locale.GERMANY, "%.1f MB", mb) + " · "
                    + Library.favorites(act).size() + " Favoriten");
        }
        if (pingValue != null) {
            pingValue.setText(pingMs < 0 ? "–" : pingMs + " ms");
            pingValue.setTextColor(pingMs < 0 ? Glass.MUTED
                    : pingMs < 60 ? Glass.OK : pingMs < 150 ? Glass.WARN : Glass.BAD);
            pingSub.setText(pingMs < 0 ? "keine Verbindung" : "1.1.1.1 · alle 6 s");
        }
    }

    /** [Prozent, lädt] – Prozent ist -1, wenn kein Akku gefunden wurde. */
    private int[] batteryState() {
        try {
            Intent intent = act.registerReceiver(null,
                    new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
            if (intent != null) {
                int level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
                int scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
                int status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1);
                int percent = level < 0 || scale <= 0 ? -1
                        : Math.round(level * 100f / scale);
                boolean charging = status == BatteryManager.BATTERY_STATUS_CHARGING
                        || status == BatteryManager.BATTERY_STATUS_FULL;
                return new int[]{percent, charging ? 1 : 0};
            }
        } catch (Exception ignored) {
        }
        return new int[]{-1, 0};
    }

    private void fillBar(LinearLayout bar, int percent) {
        if (bar == null) {
            return;
        }
        if (percent < 0) {
            bar.setVisibility(View.GONE);
            return;
        }
        bar.setVisibility(View.VISIBLE);
        int filled = Math.round(14 * Math.max(0, Math.min(100, percent)) / 100f);
        for (int i = 0; i < bar.getChildCount(); i++) {
            View segment = bar.getChildAt(i);
            segment.setBackground(rounded(i < filled ? Glass.ACCENT : 0xFF2A3448, 2));
        }
    }

    private void measurePing() {
        if (pingBusy) {
            return;
        }
        pingBusy = true;
        lastPingAt = System.currentTimeMillis();
        new Thread(() -> {
            int ms = pingHost("1.1.1.1", 443);
            if (ms < 0) {
                ms = pingHost("8.8.8.8", 53);
            }
            final int value = ms;
            handler.post(() -> {
                pingBusy = false;
                if (destroyed) {
                    return;
                }
                pingMs = value;
                if (pingValue != null) {
                    updateWidgets();
                }
            });
        }, "wallura-ping").start();
    }

    private int pingHost(String host, int port) {
        Socket socket = new Socket();
        try {
            long start = System.nanoTime();
            socket.connect(new InetSocketAddress(host, port), 1500);
            return (int) Math.max(1, (System.nanoTime() - start) / 1_000_000L);
        } catch (Exception e) {
            return -1;
        } finally {
            try {
                socket.close();
            } catch (Exception ignored) {
            }
        }
    }

    // ------------------------------------------------------------------ Schnellzugriff

    private void buildLinks(LinearLayout root) {
        String[][] items = {
                {"📶", "WLAN", Settings.ACTION_WIFI_SETTINGS},
                {"🔊", "Töne", Settings.ACTION_SOUND_SETTINGS},
                {"🔵", "Bluetooth", Settings.ACTION_BLUETOOTH_SETTINGS},
                {"🖥", "Display", Settings.ACTION_DISPLAY_SETTINGS},
                {"🔋", "Akku", Intent.ACTION_POWER_USAGE_SUMMARY},
                {"📁", "Speicher", Settings.ACTION_INTERNAL_STORAGE_SETTINGS},
                {"📱", "Apps", Settings.ACTION_APPLICATION_SETTINGS},
                {"🧩", "Wallpaper", null},
                {"＋", "Datei", null},
                {"ⓘ", "Über Wallura", null},
        };
        LinearLayout row = null;
        for (int i = 0; i < items.length; i++) {
            if (i % 2 == 0) {
                row = row();
                LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                if (i > 0) {
                    params.topMargin = Ui.dp(act, 8);
                }
                root.addView(row, params);
            }
            String glyph = items[i][0];
            String label = items[i][1];
            String action = items[i][2];
            TextView item = text(glyph + "   " + label, 11.5f, Glass.TEXT, false);
            item.setGravity(Gravity.CENTER_VERTICAL);
            item.setSingleLine(true);
            item.setEllipsize(android.text.TextUtils.TruncateAt.END);
            item.setPadding(Ui.dp(act, 14), Ui.dp(act, 13), Ui.dp(act, 12), Ui.dp(act, 13));
            item.setBackground(softChip(false, 16));
            item.setClickable(true);
            item.setFocusable(true);
            item.setOnClickListener(v -> {
                if (action != null) {
                    open(action);
                } else if ("Wallpaper".equals(label)) {
                    act.setAsWallpaper();
                } else if ("Datei".equals(label)) {
                    act.pickVideo();
                } else {
                    openAppInfo();
                }
                collapse();
            });
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
            if (i % 2 == 1) {
                params.leftMargin = Ui.dp(act, 8);
            }
            row.addView(item, params);
        }

        TextView hint = text("Öffnet die passenden Android-Seiten – nichts wird ohne dich geändert.",
                9, Glass.DIM, false);
        hint.setLineSpacing(0, 1.15f);
        LinearLayout.LayoutParams hintParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        hintParams.topMargin = Ui.dp(act, 14);
        root.addView(hint, hintParams);
    }

    private void open(String action) {
        try {
            act.startActivity(new Intent(action));
        } catch (Exception e) {
            fallbackSettings();
        }
    }

    private void openAppInfo() {
        try {
            act.startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.parse("package:" + act.getPackageName())));
        } catch (Exception e) {
            fallbackSettings();
        }
    }

    private void fallbackSettings() {
        try {
            act.startActivity(new Intent(Settings.ACTION_SETTINGS));
        } catch (Exception ignored) {
        }
    }

    // ------------------------------------------------------------------ Info

    private void buildInfo(LinearLayout root) {
        LinearLayout card = column();
        card.setPadding(Ui.dp(act, 16), Ui.dp(act, 14), Ui.dp(act, 16), Ui.dp(act, 14));
        Glass.apply(card, Glass.PANEL, 18);

        card.addView(text("Wallura", 17, Glass.TEXT, true));
        TextView version = text("Version " + act.versionName(), 10.5f, Glass.ACCENT, false);
        LinearLayout.LayoutParams versionParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        versionParams.topMargin = Ui.dp(act, 2);
        card.addView(version, versionParams);

        TextView desc = text("Notch, Taskleiste und Widgets sind eigene Designs von "
                + "Wallura – auf dem Handy genauso wie am PC.", 10, Glass.MUTED, false);
        desc.setLineSpacing(0, 1.2f);
        LinearLayout.LayoutParams descParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        descParams.topMargin = Ui.dp(act, 8);
        card.addView(desc, descParams);

        String[] lines = {
                "Glas wird gerendert – ohne Acrylic und ohne fremde Fensterinhalte.",
                "Die Notch steuert das Live-Wallpaper, auch wenn die App zu ist.",
                "Widgets zeigen Akku, Ping, Uhr und deine Bibliothek.",
                "Favoriten, Ruhezeiten und Nacht-Video wie am Desktop.",
        };
        for (String line : lines) {
            TextView bullet = text("•  " + line, 9.5f, Glass.MUTED, false);
            bullet.setLineSpacing(0, 1.2f);
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            params.topMargin = Ui.dp(act, 6);
            card.addView(bullet, params);
        }

        root.addView(card);

        TextView stats = text(act.statsText(), 9.5f, Glass.DIM, false);
        stats.setLineSpacing(0, 1.2f);
        LinearLayout.LayoutParams statsParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        statsParams.topMargin = Ui.dp(act, 12);
        root.addView(stats, statsParams);

        LinearLayout buttons = row();
        LinearLayout.LayoutParams buttonsParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        buttonsParams.topMargin = Ui.dp(act, 14);

        TextView updates = text("Nach Updates", 11, Glass.TEXT, false);
        updates.setGravity(Gravity.CENTER);
        updates.setBackground(act.getDrawable(R.drawable.bg_btn_secondary));
        updates.setClickable(true);
        updates.setOnClickListener(v -> {
            collapse();
            act.checkUpdates();
        });
        buttons.addView(updates, new LinearLayout.LayoutParams(0, Ui.dp(act, 44), 1f));

        TextView github = text("GitHub", 11, Glass.MUTED, false);
        github.setGravity(Gravity.CENTER);
        github.setBackground(act.getDrawable(R.drawable.bg_btn_ghost));
        github.setClickable(true);
        github.setOnClickListener(v -> act.openUrl("https://github.com/morretv/Wallura"));
        LinearLayout.LayoutParams githubParams = new LinearLayout.LayoutParams(
                0, Ui.dp(act, 44), 1f);
        githubParams.leftMargin = Ui.dp(act, 8);
        buttons.addView(github, githubParams);
        root.addView(buttons, buttonsParams);

        TextView footer = text("© 2026 MorreTv · Open Source (MIT)", 9, Glass.DIM, false);
        LinearLayout.LayoutParams footerParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        footerParams.topMargin = Ui.dp(act, 14);
        footerParams.bottomMargin = Ui.dp(act, 4);
        root.addView(footer, footerParams);
    }

    // ------------------------------------------------------------------ Bausteine

    private TextView text(String value, float sizeSp, int color, boolean bold) {
        TextView view = new TextView(act);
        view.setText(value);
        view.setTextSize(sizeSp);
        view.setTextColor(color);
        view.setTypeface(Typeface.create("sans-serif", bold ? Typeface.BOLD : Typeface.NORMAL));
        return view;
    }

    private LinearLayout row() {
        LinearLayout layout = new LinearLayout(act);
        layout.setOrientation(LinearLayout.HORIZONTAL);
        return layout;
    }

    private LinearLayout column() {
        LinearLayout layout = new LinearLayout(act);
        layout.setOrientation(LinearLayout.VERTICAL);
        return layout;
    }

    private GradientDrawable rounded(int color, float radiusDp) {
        GradientDrawable drawable = new GradientDrawable();
        drawable.setColor(color);
        drawable.setCornerRadius(Math.max(0, Ui.dp(act, radiusDp)));
        return drawable;
    }

    /** Chip mit feiner Kante – aktiv in Akzentfarbe, sonst ruhig dunkel. */
    private GradientDrawable softChip(boolean active, float radiusDp) {
        GradientDrawable drawable = new GradientDrawable();
        drawable.setColor(active ? Glass.CHIP_ACTIVE : Glass.CHIP);
        drawable.setCornerRadius(Math.max(0, Ui.dp(act, radiusDp)));
        drawable.setStroke(Math.max(1, Ui.dp(act, 1)),
                active ? Glass.withAlpha(Glass.ACCENT, 120) : Glass.BORDER);
        return drawable;
    }

    private Card card(String label) {
        Card card = new Card();
        card.root = new FrameLayout(act);
        Glass.apply(card.root, Glass.PANEL, 18);

        LinearLayout inner = column();
        inner.setPadding(Ui.dp(act, 18), Ui.dp(act, 12), Ui.dp(act, 12), Ui.dp(act, 12));

        TextView labelView = text(label, 8.5f, Glass.DIM, true);
        labelView.setLetterSpacing(0.12f);
        inner.addView(labelView);

        card.value = text("–", 23, Glass.TEXT, true);
        LinearLayout.LayoutParams valueParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        valueParams.topMargin = Ui.dp(act, 2);
        inner.addView(card.value, valueParams);

        card.sub = text("", 9, Glass.MUTED, false);
        card.sub.setLineSpacing(0, 1.15f);
        card.sub.setMaxLines(2);
        LinearLayout.LayoutParams subParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        subParams.topMargin = Ui.dp(act, 4);
        inner.addView(card.sub, subParams);

        card.bar = row();
        card.bar.setVisibility(View.GONE);
        LinearLayout.LayoutParams barParams = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, Ui.dp(act, 6));
        barParams.topMargin = Ui.dp(act, 10);
        for (int i = 0; i < 14; i++) {
            View segment = new View(act);
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0,
                    ViewGroup.LayoutParams.MATCH_PARENT, 1f);
            params.rightMargin = i == 13 ? 0 : Ui.dp(act, 2);
            segment.setBackground(rounded(0xFF2A3448, 2));
            card.bar.addView(segment, params);
        }
        inner.addView(card.bar, barParams);

        FrameLayout.LayoutParams innerParams = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        card.root.addView(inner, innerParams);

        View accent = new View(act);
        accent.setBackground(rounded(Glass.ACCENT, 2));
        FrameLayout.LayoutParams accentParams = new FrameLayout.LayoutParams(
                Ui.dp(act, 3), Ui.dp(act, 42), Gravity.LEFT | Gravity.CENTER_VERTICAL);
        accentParams.leftMargin = Ui.dp(act, 8);
        card.root.addView(accent, accentParams);
        return card;
    }

    private void addCard(LinearLayout row, View card) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        if (row.getChildCount() > 0) {
            params.leftMargin = Ui.dp(act, 10);
        }
        row.addView(card, params);
    }

    private static final class Card {
        FrameLayout root;
        TextView value;
        TextView sub;
        LinearLayout bar;
    }
}
