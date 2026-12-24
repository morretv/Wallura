package de.wallura.app;

import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Kleine Fabriken für die Bausteine der Handy-Oberfläche. */
final class Ui {

    static final int PRIMARY = 0;
    static final int SECONDARY = 1;
    static final int DANGER = 2;
    static final int GHOST = 3;
    static final int CHIP_ON = 4;
    static final int CHIP_OFF = 5;

    private Ui() {
    }

    static int dp(Context c, float value) {
        return Math.round(c.getResources().getDisplayMetrics().density * value);
    }

    static int col(Context c, int resId) {
        return c.getColor(resId);
    }

    static TextView text(Context c, String value, float sizeSp, int color, boolean bold) {
        TextView t = new TextView(c);
        t.setText(value);
        t.setTextSize(sizeSp);
        t.setTextColor(color);
        t.setTypeface(Typeface.create("sans-serif", bold ? Typeface.BOLD : Typeface.NORMAL));
        return t;
    }

    /** Knopf im Stil der App (primär, secondary, danger, ghost, chips). */
    static TextView pill(Context c, String label, int kind) {
        int colorRes;
        int background;
        switch (kind) {
            case PRIMARY:
                colorRes = R.color.on_accent;
                background = R.drawable.bg_btn_primary;
                break;
            case DANGER:
                colorRes = R.color.danger_text;
                background = R.drawable.bg_btn_danger;
                break;
            case GHOST:
                colorRes = R.color.muted;
                background = R.drawable.bg_btn_ghost;
                break;
            case CHIP_ON:
                colorRes = R.color.accent;
                background = R.drawable.bg_chip_on;
                break;
            case CHIP_OFF:
                colorRes = R.color.muted;
                background = R.drawable.bg_chip_off;
                break;
            default:
                colorRes = R.color.text;
                background = R.drawable.bg_btn_secondary;
                break;
        }
        boolean chip = kind == CHIP_ON || kind == CHIP_OFF;
        TextView t = text(c, label, chip ? 12 : 13, col(c, colorRes),
                kind == PRIMARY || kind == CHIP_ON);
        t.setGravity(Gravity.CENTER);
        t.setBackgroundResource(background);
        t.setPadding(dp(c, chip ? 15 : 18), dp(c, chip ? 9 : 11),
                dp(c, chip ? 15 : 18), dp(c, chip ? 9 : 11));
        t.setMinHeight(dp(c, chip ? 38 : 46));
        t.setMinWidth(0);
        t.setClickable(true);
        t.setFocusable(true);
        return t;
    }

    /** Abschnitt: kleine Akzentlinie, Überschrift und Karte, die die Zeilen aufnimmt. */
    static LinearLayout section(Context c, LinearLayout parent, String title) {
        LinearLayout head = new LinearLayout(c);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);

        View rail = new View(c);
        rail.setBackgroundResource(R.drawable.bg_accent_bar);
        LinearLayout.LayoutParams railParams = new LinearLayout.LayoutParams(
                dp(c, 3), dp(c, 14));
        railParams.rightMargin = dp(c, 8);
        head.addView(rail, railParams);

        TextView headline = text(c, title, 13.5f, col(c, R.color.text), true);
        headline.setLetterSpacing(0.02f);
        head.addView(headline);

        LinearLayout.LayoutParams headlineParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        headlineParams.topMargin = dp(c, 22);
        headlineParams.bottomMargin = dp(c, 9);
        headlineParams.leftMargin = dp(c, 2);
        parent.addView(head, headlineParams);

        LinearLayout card = new LinearLayout(c);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackgroundResource(R.drawable.bg_card);
        int pad = dp(c, 16);
        card.setPadding(pad, dp(c, 8), pad, dp(c, 8));
        LinearLayout.LayoutParams cardParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        cardParams.bottomMargin = dp(c, 12);
        parent.addView(card, cardParams);
        return card;
    }

    /**
     * Zeile in einer Karte: Titel und Beschreibung übereinander, die Steuerelemente
     * kommen darunter in {@link #controls}. So bleibt auf dem Handy alles lesbar.
     */
    static LinearLayout block(Context c, LinearLayout card, String title, String desc) {
        LinearLayout box = new LinearLayout(c);
        box.setOrientation(LinearLayout.VERTICAL);

        TextView titleView = text(c, title, 14.5f, col(c, R.color.text), false);
        titleView.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        box.addView(titleView);

        TextView descView = null;
        if (desc != null && !desc.isEmpty()) {
            descView = text(c, desc, 11.5f, col(c, R.color.muted), false);
            descView.setLineSpacing(dp(c, 1.5f), 1.2f);
            LinearLayout.LayoutParams descParams = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            descParams.topMargin = dp(c, 3);
            box.addView(descView, descParams);
        }
        box.setTag(descView);

        LinearLayout.LayoutParams boxParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        boxParams.topMargin = dp(c, 9);
        boxParams.bottomMargin = dp(c, 10);
        card.addView(box, boxParams);
        return box;
    }

    /** Eigene Zeile unter Titel/Beschreibung, in die die Steuerelemente kommen. */
    static LinearLayout controls(Context c, LinearLayout block) {
        LinearLayout row = new LinearLayout(c);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        params.topMargin = dp(c, 11);
        block.addView(row, params);
        return row;
    }

    /**
     * Chip-Reihe, die auf schmalen Handys seitlich scrollt, statt gequetscht zu werden.
     * Die Reihe hängt danach schon in der Karte.
     */
    static LinearLayout chipScroll(Context c, LinearLayout card) {
        LinearLayout row = new LinearLayout(c);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        HorizontalScrollView scroll = new HorizontalScrollView(c);
        scroll.setHorizontalScrollBarEnabled(false);
        scroll.addView(row, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT));
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        params.bottomMargin = dp(c, 7);
        card.addView(scroll, params);
        return row;
    }

    /** Volle Breite für ein einzelnes Steuerelement in {@link #controls}. */
    static void wide(LinearLayout row, View view) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
                0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        row.addView(view, params);
    }
}
