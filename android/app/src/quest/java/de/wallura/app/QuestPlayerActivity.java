package de.wallura.app;

import android.app.Activity;
import android.content.res.Configuration;
import android.os.Bundle;
import android.text.TextUtils;
import android.util.DisplayMetrics;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.VideoView;

import java.io.File;

/**
 * Nur in der Quest-Fassung in der AndroidManifest eingetragen (Build-Typ "quest").
 * Horizon OS kennt keine Live-Wallpaper, deshalb läuft das gewählte Video hier im
 * eigenen 2D-Fenster – in Endlosschleife und mit Ton über die Gerätelautstärke.
 */
public class QuestPlayerActivity extends Activity {

    static final String EXTRA_VIDEO = "wallura.video";
    static final String EXTRA_TITLE = "wallura.title";

    private VideoView video;
    private TextView playPause;
    private boolean paused;
    private int videoWidth;
    private int videoHeight;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(Ui.col(this, R.color.bg));

        video = new VideoView(this);
        FrameLayout.LayoutParams videoParams = new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT);
        videoParams.gravity = Gravity.CENTER;
        root.addView(video, videoParams);

        final TextView title = Ui.text(this, titleText(), 15.5f, Ui.col(this, R.color.text), true);
        title.setSingleLine(true);
        title.setEllipsize(TextUtils.TruncateAt.END);

        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackgroundResource(R.drawable.bg_bar);
        // Dasselbe gerenderte Glas wie Dock und Notch.
        Glass.apply(bar, Glass.BAR, 26);
        int pad = Ui.dp(this, 14);
        bar.setPadding(pad, pad, pad, pad);
        FrameLayout.LayoutParams barParams = new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT);
        barParams.gravity = Gravity.BOTTOM;
        barParams.setMargins(Ui.dp(this, 12), 0, Ui.dp(this, 12), Ui.dp(this, 12));
        root.addView(bar, barParams);

        LinearLayout.LayoutParams titleParams = new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        titleParams.leftMargin = Ui.dp(this, 4);
        titleParams.rightMargin = Ui.dp(this, 10);
        bar.addView(title, titleParams);

        playPause = Ui.pill(this, "⏸", Ui.SECONDARY);
        playPause.setOnClickListener(v -> toggle());
        bar.addView(playPause);

        TextView close = Ui.pill(this, "Schließen", Ui.GHOST);
        LinearLayout.LayoutParams closeParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        closeParams.leftMargin = Ui.dp(this, 8);
        close.setOnClickListener(v -> finish());
        bar.addView(close, closeParams);

        setContentView(root);

        File file = videoFile();
        if (file == null) {
            title.setText("Kein Video gewählt");
            playPause.setEnabled(false);
            return;
        }
        video.setVideoPath(file.getAbsolutePath());
        video.setOnPreparedListener(mp -> {
            mp.setLooping(true);
            videoWidth = mp.getVideoWidth();
            videoHeight = mp.getVideoHeight();
            applyAspect();
            video.start();
        });
        video.setOnErrorListener((mp, what, extra) -> {
            title.setText("Video lässt sich nicht abspielen");
            return true;
        });
        Library.markPlayed(this, file.getAbsolutePath());
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (video != null && !paused) {
            video.start();
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        if (video != null && video.isPlaying()) {
            paused = true;
            video.pause();
            syncButton();
        }
    }

    @Override
    protected void onDestroy() {
        if (video != null) {
            try {
                video.stopPlayback();
            } catch (Exception ignored) {
            }
        }
        super.onDestroy();
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        applyAspect();
    }

    /** Video seitenverhältnistreu in das Fenster einpassen. */
    private void applyAspect() {
        if (video == null || videoWidth <= 0 || videoHeight <= 0) {
            return;
        }
        DisplayMetrics metrics = getResources().getDisplayMetrics();
        float maxWidth = metrics.widthPixels * 0.94f;
        float maxHeight = metrics.heightPixels * 0.82f;
        float scale = Math.min(maxWidth / videoWidth, maxHeight / videoHeight);
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
                Math.round(videoWidth * scale), Math.round(videoHeight * scale));
        params.gravity = Gravity.CENTER;
        video.setLayoutParams(params);
    }

    private void toggle() {
        if (video == null) {
            return;
        }
        if (video.isPlaying()) {
            video.pause();
            paused = true;
        } else {
            video.start();
            paused = false;
        }
        syncButton();
    }

    private void syncButton() {
        if (playPause != null) {
            playPause.setText(paused ? "▶" : "⏸");
        }
    }

    private File videoFile() {
        String path = getIntent().getStringExtra(EXTRA_VIDEO);
        if (path == null) {
            return null;
        }
        File file = new File(path);
        return file.isFile() ? file : null;
    }

    private String titleText() {
        String extra = getIntent().getStringExtra(EXTRA_TITLE);
        if (extra != null && !extra.trim().isEmpty()) {
            return extra;
        }
        File file = videoFile();
        return file == null ? "Wallura" : file.getName();
    }
}
