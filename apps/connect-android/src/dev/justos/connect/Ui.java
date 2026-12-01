package dev.justos.connect;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.os.Build;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.Switch;
import android.widget.TextView;

/**
 * A small Material 3 kit for views made in code: the colour scheme (light and
 * dark, from the justapps palette), the type scale and the components the
 * screens use.
 */
final class Ui {
    private Ui() {}

    /** The brand orange, for notifications. */
    static final int ACCENT = 0xffff5a1f;

    // The colour scheme, set by init() from the system's light/dark mode.
    static boolean dark = true;
    static int SURFACE, SURF_LOW, SURF, SURF_HIGH, SURF_HIGHEST;
    static int ON_SURFACE, ON_VAR, OUTLINE, OUTLINE_VAR;
    static int PRIM, ON_PRIM, PRIM_C, ON_PRIM_C, SEC_C, ON_SEC_C;
    static int ERROR, SUCCESS;
    /** Older names, kept for the views that draw themselves. */
    static int TEXT, TEXT_DIM, CARD;

    // Button styles.
    static final int FILLED = 0;
    static final int TONAL = 1;
    static final int OUTLINED = 2;
    static final int TEXT_BTN = 3;
    static final int DANGER = 4;
    static final int PRIMARY = FILLED;
    static final int SECONDARY = TONAL;

    static {
        scheme(true);
    }

    static void init(Context c) {
        int mode = c.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        scheme(mode != Configuration.UI_MODE_NIGHT_NO);
    }

    private static void scheme(boolean d) {
        dark = d;
        if (d) {
            SURFACE = 0xff141414;
            SURF_LOW = 0xff1b1b1b;
            SURF = 0xff201f1f;
            SURF_HIGH = 0xff2a2928;
            SURF_HIGHEST = 0xff353433;
            ON_SURFACE = 0xfff2efe6;
            ON_VAR = 0xffb8b2aa;
            OUTLINE = 0xff8e8781;
            OUTLINE_VAR = 0xff3f3a36;
            PRIM = 0xffff5a1f;
            ON_PRIM = 0xff1a0800;
            PRIM_C = 0xff5c1e06;
            ON_PRIM_C = 0xffffdbcf;
            SEC_C = 0xff3a2e29;
            ON_SEC_C = 0xfff6ded4;
            ERROR = 0xffffb4ab;
            SUCCESS = 0xff7ddc8a;
        } else {
            SURFACE = 0xfffff8f6;
            SURF_LOW = 0xfffff1ec;
            SURF = 0xfffbebe5;
            SURF_HIGH = 0xfff5e5df;
            SURF_HIGHEST = 0xffefdfd9;
            ON_SURFACE = 0xff231915;
            ON_VAR = 0xff53433e;
            OUTLINE = 0xff85736d;
            OUTLINE_VAR = 0xffd8c2ba;
            PRIM = 0xffb02f00;
            ON_PRIM = 0xffffffff;
            PRIM_C = 0xffffdbd0;
            ON_PRIM_C = 0xff3a0b00;
            SEC_C = 0xfff7ded5;
            ON_SEC_C = 0xff2c1610;
            ERROR = 0xffba1a1a;
            SUCCESS = 0xff1e7b34;
        }
        TEXT = ON_SURFACE;
        TEXT_DIM = ON_VAR;
        CARD = SURF_HIGH;
    }

    // ------------------------------------------------------------------
    // Basics

    static int dp(Context c, float v) {
        return Math.round(v * c.getResources().getDisplayMetrics().density);
    }

    static int alpha(int color, float a) {
        return (Math.round(a * 255) << 24) | (color & 0xffffff);
    }

    static GradientDrawable rounded(int color, float radiusPx) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(radiusPx);
        return d;
    }

    static GradientDrawable rounded(int color, float[] radiiPx) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadii(radiiPx);
        return d;
    }

    /** A background with a ripple in the colour of the content on it. */
    static Drawable pressable(Context c, int color, float radiusDp) {
        return pressable(color, rounded(color, dp(c, radiusDp)), ON_SURFACE);
    }

    static Drawable pressable(int color, GradientDrawable shape, int content) {
        GradientDrawable mask = new GradientDrawable();
        mask.setColor(0xffffffff);
        float[] r = shape.getCornerRadii();
        if (r != null) mask.setCornerRadii(r);
        else mask.setCornerRadius(shape.getCornerRadius());
        return new RippleDrawable(ColorStateList.valueOf(alpha(content, 0.12f)), shape, mask);
    }

    static LinearLayout column(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    static LinearLayout row(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.HORIZONTAL);
        l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }

    static TextView text(Context c, CharSequence s, float sp, int color, boolean medium) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        t.setTypeface(Typeface.create(medium ? "sans-serif-medium" : "sans-serif", Typeface.NORMAL));
        t.setIncludeFontPadding(false);
        t.setLineSpacing(0, 1.15f);
        return t;
    }

    // The M3 type scale.
    static TextView headline(Context c, CharSequence s) {
        return text(c, s, 28, ON_SURFACE, false);
    }

    static TextView titleLarge(Context c, CharSequence s) {
        return text(c, s, 22, ON_SURFACE, false);
    }

    static TextView title(Context c, CharSequence s) {
        return text(c, s, 16, ON_SURFACE, true);
    }

    static TextView body(Context c, CharSequence s) {
        return text(c, s, 14, ON_VAR, false);
    }

    static ImageView icon(Context c, int res, int color, int sizeDp) {
        ImageView v = new ImageView(c);
        v.setImageResource(res);
        v.setImageTintList(ColorStateList.valueOf(color));
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp)));
        return v;
    }

    static LinearLayout.LayoutParams weighted(Context c, float weight, int gapDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, weight);
        lp.rightMargin = dp(c, gapDp);
        return lp;
    }

    static LinearLayout.LayoutParams matchWrap() {
        return new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    static LinearLayout.LayoutParams margins(Context c, int top, int bottom) {
        LinearLayout.LayoutParams lp = matchWrap();
        lp.topMargin = dp(c, top);
        lp.bottomMargin = dp(c, bottom);
        return lp;
    }

    // ------------------------------------------------------------------
    // Components

    /** A section label: labelLarge in the primary colour. */
    static TextView section(Context c, int res) {
        TextView t = text(c, c.getString(res), 14, PRIM, true);
        t.setPadding(dp(c, 4), dp(c, 20), dp(c, 4), dp(c, 10));
        return t;
    }

    /** A filled card on surfaceContainer, 24dp corners. */
    static LinearLayout card(Context c) {
        return card(c, SURF);
    }

    static LinearLayout card(Context c, int color) {
        LinearLayout l = column(c);
        l.setBackground(rounded(color, dp(c, 24)));
        int p = dp(c, 20);
        l.setPadding(p, p, p, p);
        l.setLayoutParams(matchWrap());
        return l;
    }

    /** Pill-shaped M3 button: filled, tonal, outlined, text or danger. */
    static Button button(Context c, CharSequence label, int style) {
        Button b = new Button(c);
        b.setText(label);
        b.setAllCaps(false);
        b.setTextSize(14);
        b.setLetterSpacing(0.01f);
        b.setStateListAnimator(null);
        b.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        styleButton(c, b, style);
        b.setPadding(dp(c, style == TEXT_BTN ? 12 : 24), 0, dp(c, style == TEXT_BTN ? 12 : 24), 0);
        b.setMinHeight(dp(c, 48));
        b.setMinimumHeight(dp(c, 48));
        b.setMinWidth(0);
        b.setMinimumWidth(0);
        b.setGravity(Gravity.CENTER);
        return b;
    }

    static Button button(Context c, int res, int style) {
        return button(c, c.getString(res), style);
    }

    /** A button with a leading icon. */
    static Button button(Context c, int res, int style, int iconRes) {
        Button b = button(c, c.getString(res), style);
        Drawable d = c.getDrawable(iconRes).mutate();
        int s = dp(c, 18);
        d.setBounds(0, 0, s, s);
        d.setTint(b.getCurrentTextColor());
        b.setCompoundDrawablesRelative(d, null, null, null);
        b.setCompoundDrawablePadding(dp(c, 8));
        b.setPadding(dp(c, style == TEXT_BTN ? 12 : 16), 0, dp(c, style == TEXT_BTN ? 16 : 24), 0);
        return b;
    }

    private static void styleButton(Context c, Button b, int style) {
        int fill, content;
        switch (style) {
            case FILLED:
                fill = PRIM;
                content = ON_PRIM;
                break;
            case TONAL:
                fill = SEC_C;
                content = ON_SEC_C;
                break;
            case DANGER:
                fill = 0;
                content = ERROR;
                break;
            default:
                fill = 0;
                content = PRIM;
                break;
        }
        // Buttons are 40dp tall inside a 48dp touch target.
        GradientDrawable shape = rounded(fill, dp(c, 20));
        if (style == OUTLINED) shape.setStroke(dp(c, 1), OUTLINE);
        if (style == DANGER) shape.setStroke(dp(c, 1), alpha(ERROR, 0.5f));
        Drawable bg = pressable(fill, shape, content);
        b.setBackground(new InsetDrawable(bg, 0, dp(c, 4), 0, dp(c, 4)));
        b.setTextColor(new ColorStateList(new int[][] {{-android.R.attr.state_enabled}, {}},
                new int[] {alpha(ON_SURFACE, 0.38f), content}));
    }

    /** A 48dp round icon button; {@code filled} gives it a tonal container. */
    static ImageView iconButton(Context c, int res, int descRes, boolean filled) {
        ImageView v = new ImageView(c);
        v.setImageResource(res);
        v.setImageTintList(ColorStateList.valueOf(filled ? ON_SEC_C : ON_VAR));
        v.setScaleType(ImageView.ScaleType.CENTER_INSIDE);
        int p = dp(c, 12);
        v.setPadding(p, p, p, p);
        GradientDrawable shape = new GradientDrawable();
        shape.setShape(GradientDrawable.OVAL);
        shape.setColor(filled ? SEC_C : 0);
        v.setBackground(new RippleDrawable(ColorStateList.valueOf(alpha(ON_SURFACE, 0.12f)), shape,
                filled ? null : ovalMask()));
        v.setContentDescription(c.getString(descRes));
        v.setClickable(true);
        v.setFocusable(true);
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(c, 48), dp(c, 48)));
        return v;
    }

    private static Drawable ovalMask() {
        GradientDrawable m = new GradientDrawable();
        m.setShape(GradientDrawable.OVAL);
        m.setColor(0xffffffff);
        return m;
    }

    /** An icon on a round coloured container (a list item's leading element). */
    static FrameLayout badge(Context c, int res, int bg, int fg, int sizeDp) {
        FrameLayout f = new FrameLayout(c);
        GradientDrawable d = new GradientDrawable();
        d.setShape(GradientDrawable.OVAL);
        d.setColor(bg);
        f.setBackground(d);
        ImageView i = icon(c, res, fg, sizeDp / 2);
        f.addView(i, new FrameLayout.LayoutParams(dp(c, sizeDp / 2f), dp(c, sizeDp / 2f), Gravity.CENTER));
        f.setLayoutParams(new LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp)));
        return f;
    }

    /** The app's mark: the Link symbol on its ink tile. */
    static ImageView logo(Context c, int sizeDp) {
        ImageView v = new ImageView(c);
        v.setImageResource(R.drawable.logo);
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp)));
        return v;
    }

    /**
     * Corners for item {@code i} of {@code n} in a grouped list: the group is
     * rounded at its ends, the items between are only slightly rounded.
     */
    static float[] segment(Context c, int i, int n) {
        float big = dp(c, 24), small = dp(c, 6);
        float top = i == 0 ? big : small, bottom = i == n - 1 ? big : small;
        return new float[] {top, top, top, top, bottom, bottom, bottom, bottom};
    }

    /**
     * A list item: a leading badge, a headline with supporting text and an
     * optional trailing view, on a segment of a grouped list.
     */
    static LinearLayout listItem(Context c, int iconRes, CharSequence headline, CharSequence supporting,
            View trailing, int i, int n, View.OnClickListener click) {
        LinearLayout item = row(c);
        GradientDrawable shape = rounded(SURF, segment(c, i, n));
        item.setBackground(click != null ? pressable(SURF, shape, ON_SURFACE) : shape);
        item.setPadding(dp(c, 16), dp(c, 14), dp(c, trailing != null ? 8 : 16), dp(c, 14));
        item.setMinimumHeight(dp(c, 72));
        if (iconRes != 0) {
            FrameLayout b = badge(c, iconRes, SEC_C, ON_SEC_C, 40);
            LinearLayout.LayoutParams blp = (LinearLayout.LayoutParams) b.getLayoutParams();
            blp.rightMargin = dp(c, 16);
            item.addView(b, blp);
        }
        LinearLayout texts = column(c);
        texts.addView(title(c, headline));
        if (supporting != null) {
            TextView s = body(c, supporting);
            s.setPadding(0, dp(c, 4), 0, 0);
            texts.addView(s);
        }
        item.addView(texts, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (trailing != null) item.addView(trailing);
        if (click != null) item.setOnClickListener(click);
        LinearLayout.LayoutParams lp = matchWrap();
        lp.bottomMargin = dp(c, 2);
        item.setLayoutParams(lp);
        return item;
    }

    /** A small label chip, e.g. "Paired". */
    static TextView chip(Context c, CharSequence label) {
        TextView t = text(c, label, 12, ON_SEC_C, true);
        t.setBackground(rounded(SEC_C, dp(c, 8)));
        t.setPadding(dp(c, 10), dp(c, 5), dp(c, 10), dp(c, 5));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.rightMargin = dp(c, 8);
        t.setLayoutParams(lp);
        return t;
    }

    /** A big action tile for the grid on the home screen. */
    static LinearLayout tile(Context c, int iconRes, CharSequence label, boolean primary, View.OnClickListener l) {
        int bg = primary ? PRIM : SURF_HIGH;
        int fg = primary ? ON_PRIM : ON_SURFACE;
        LinearLayout t = column(c);
        t.setBackground(pressable(bg, rounded(bg, dp(c, 24)), fg));
        int p = dp(c, 16);
        t.setPadding(p, p, p, p);
        t.setMinimumHeight(dp(c, 104));
        ImageView i = icon(c, iconRes, primary ? ON_PRIM : PRIM, 26);
        t.addView(i);
        View space = new View(c);
        t.addView(space, new LinearLayout.LayoutParams(1, 0, 1));
        TextView tv = text(c, label, 16, fg, true);
        tv.setPadding(0, dp(c, 16), 0, 0);
        t.addView(tv);
        t.setClickable(true);
        t.setFocusable(true);
        t.setOnClickListener(l);
        return t;
    }

    /** Rows of two tiles. */
    static LinearLayout grid(Context c, View... tiles) {
        LinearLayout g = column(c);
        for (int i = 0; i < tiles.length; i += 2) {
            LinearLayout r = row(c);
            r.setGravity(Gravity.FILL_VERTICAL);
            boolean pair = i + 1 < tiles.length;
            LinearLayout.LayoutParams a = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1);
            if (pair) a.rightMargin = dp(c, 8);
            r.addView(tiles[i], a);
            // An odd last tile takes the whole row.
            if (pair) r.addView(tiles[i + 1], new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1));
            LinearLayout.LayoutParams lp = matchWrap();
            lp.bottomMargin = dp(c, 8);
            g.addView(r, lp);
        }
        return g;
    }

    /** A small key chip for rows of keys; toggled ones are filled. */
    static Button keyButton(Context c, CharSequence label) {
        Button b = new Button(c);
        b.setText(label);
        b.setAllCaps(false);
        b.setTextSize(14);
        b.setStateListAnimator(null);
        b.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        b.setPadding(dp(c, 14), 0, dp(c, 14), 0);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setMinWidth(dp(c, 44));
        b.setMinimumWidth(dp(c, 44));
        setToggled(c, b, false);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(c, 40));
        lp.rightMargin = dp(c, 6);
        b.setLayoutParams(lp);
        return b;
    }

    /** Marks a key chip as on (a held modifier) or off. */
    static void setToggled(Context c, Button b, boolean on) {
        int bg = on ? PRIM : SURF_HIGH;
        int fg = on ? ON_PRIM : ON_SURFACE;
        b.setBackground(pressable(bg, rounded(bg, dp(c, 12)), fg));
        b.setTextColor(fg);
    }

    /** An outlined text field. */
    static EditText input(Context c, CharSequence hint, int inputType) {
        EditText e = new EditText(c);
        e.setHint(hint);
        e.setInputType(inputType == 0 ? InputType.TYPE_CLASS_TEXT : inputType);
        e.setTextColor(ON_SURFACE);
        e.setHintTextColor(ON_VAR);
        e.setTextSize(16);
        e.setSingleLine(true);
        float r = dp(c, 12);
        GradientDrawable focused = rounded(0, r);
        focused.setStroke(dp(c, 2), PRIM);
        GradientDrawable normal = rounded(0, r);
        normal.setStroke(dp(c, 1), OUTLINE);
        StateListDrawable bg = new StateListDrawable();
        bg.addState(new int[] {android.R.attr.state_focused}, focused);
        bg.addState(new int[] {}, normal);
        e.setBackground(bg);
        e.setPadding(dp(c, 16), dp(c, 16), dp(c, 16), dp(c, 16));
        e.setHighlightColor(alpha(PRIM, 0.3f));
        if (Build.VERSION.SDK_INT >= 29) {
            GradientDrawable cursor = rounded(PRIM, 0);
            cursor.setSize(dp(c, 2), dp(c, 20));
            e.setTextCursorDrawable(cursor);
        }
        return e;
    }

    /** A switch in the M3 shape: a 52x32 track and a round thumb. */
    static Switch toggle(Context c) {
        Switch s = new Switch(c);
        GradientDrawable onThumb = new GradientDrawable();
        onThumb.setShape(GradientDrawable.OVAL);
        onThumb.setColor(ON_PRIM);
        onThumb.setSize(dp(c, 24), dp(c, 24));
        GradientDrawable offThumb = new GradientDrawable();
        offThumb.setShape(GradientDrawable.OVAL);
        offThumb.setColor(OUTLINE);
        offThumb.setSize(dp(c, 16), dp(c, 16));
        StateListDrawable thumb = new StateListDrawable();
        thumb.addState(new int[] {android.R.attr.state_checked}, new InsetDrawable(onThumb, dp(c, 1), dp(c, 4), dp(c, 1), dp(c, 4)));
        thumb.addState(new int[] {}, new InsetDrawable(offThumb, dp(c, 5), dp(c, 8), dp(c, 5), dp(c, 8)));
        GradientDrawable onTrack = rounded(PRIM, dp(c, 16));
        onTrack.setSize(dp(c, 52), dp(c, 32));
        GradientDrawable offTrack = rounded(SURF_HIGHEST, dp(c, 16));
        offTrack.setStroke(dp(c, 2), OUTLINE);
        offTrack.setSize(dp(c, 52), dp(c, 32));
        StateListDrawable track = new StateListDrawable();
        track.addState(new int[] {android.R.attr.state_checked}, onTrack);
        track.addState(new int[] {}, offTrack);
        s.setThumbDrawable(thumb);
        s.setTrackDrawable(track);
        s.setSwitchMinWidth(dp(c, 52));
        s.setShowText(false);
        return s;
    }

    static ProgressBar spinner(Context c, int sizeDp) {
        ProgressBar p = new ProgressBar(c, null, android.R.attr.progressBarStyleSmall);
        p.setIndeterminateTintList(ColorStateList.valueOf(PRIM));
        p.setLayoutParams(new LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp)));
        return p;
    }

    /**
     * A top app bar: an optional back button, the title, and room for
     * actions on the right (returned bar's last children).
     */
    static LinearLayout topBar(Activity a, CharSequence title, boolean back) {
        LinearLayout bar = row(a);
        bar.setMinimumHeight(dp(a, 64));
        if (back) {
            ImageView b = iconButton(a, R.drawable.ic_back, R.string.back, false);
            b.setImageTintList(ColorStateList.valueOf(ON_SURFACE));
            b.setOnClickListener(v -> a.finish());
            LinearLayout.LayoutParams blp = (LinearLayout.LayoutParams) b.getLayoutParams();
            blp.rightMargin = dp(a, 4);
            bar.addView(b, blp);
        }
        TextView t = titleLarge(a, title);
        t.setSingleLine(true);
        t.setEllipsize(android.text.TextUtils.TruncateAt.END);
        bar.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        bar.setTag(t);
        return bar;
    }

    // ------------------------------------------------------------------
    // Dialogs

    static M3Dialog dialog(Activity a) {
        return new M3Dialog(a);
    }

    /** A basic M3 dialog: 28dp corners, headline, text, content and text buttons. */
    static final class M3Dialog {
        private final Activity a;
        final Dialog d;
        private final LinearLayout box;
        private Button pos, neg;
        private Runnable onCancel;

        M3Dialog(Activity a) {
            this.a = a;
            d = new Dialog(a);
            d.requestWindowFeature(Window.FEATURE_NO_TITLE);
            box = column(a);
            box.setBackground(rounded(SURF_HIGH, dp(a, 28)));
            box.setPadding(dp(a, 24), dp(a, 24), dp(a, 24), dp(a, 16));
            d.setContentView(box);
            d.setOnCancelListener(x -> {
                if (onCancel != null) onCancel.run();
            });
        }

        M3Dialog icon(int res) {
            ImageView i = Ui.icon(a, res, PRIM, 24);
            LinearLayout.LayoutParams lp = (LinearLayout.LayoutParams) i.getLayoutParams();
            lp.gravity = Gravity.CENTER_HORIZONTAL;
            lp.bottomMargin = dp(a, 16);
            box.addView(i, lp);
            return this;
        }

        M3Dialog title(CharSequence s) {
            TextView t = text(a, s, 24, ON_SURFACE, false);
            t.setPadding(0, 0, 0, dp(a, 16));
            if (box.getChildCount() > 0) t.setGravity(Gravity.CENTER_HORIZONTAL);
            box.addView(t, matchWrap());
            return this;
        }

        M3Dialog title(int res) {
            return title(a.getString(res));
        }

        M3Dialog message(CharSequence s) {
            TextView t = text(a, s, 14, ON_VAR, false);
            t.setLineSpacing(0, 1.3f);
            box.addView(t, matchWrap());
            return this;
        }

        M3Dialog message(int res) {
            return message(a.getString(res));
        }

        M3Dialog view(View v) {
            box.addView(v, margins(a, 16, 0));
            return this;
        }

        M3Dialog positive(int res, Runnable r) {
            pos = button(a, res, TEXT_BTN);
            pos.setOnClickListener(v -> {
                d.dismiss();
                if (r != null) r.run();
            });
            return this;
        }

        M3Dialog negative(int res, Runnable r) {
            neg = button(a, res, TEXT_BTN);
            neg.setOnClickListener(v -> {
                d.dismiss();
                if (r != null) r.run();
            });
            onCancel = r;
            return this;
        }

        M3Dialog cancelable(boolean c) {
            d.setCancelable(c);
            return this;
        }

        M3Dialog show() {
            LinearLayout buttons = row(a);
            buttons.setGravity(Gravity.END | Gravity.CENTER_VERTICAL);
            if (neg != null) buttons.addView(neg);
            if (pos != null) {
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                lp.leftMargin = dp(a, 8);
                buttons.addView(pos, lp);
            }
            box.addView(buttons, margins(a, 20, 0));
            d.show();
            Window w = d.getWindow();
            if (w != null) {
                w.setBackgroundDrawable(new ColorDrawable(0));
                int screen = a.getResources().getDisplayMetrics().widthPixels;
                w.setLayout(Math.min(dp(a, 560), screen - dp(a, 48)), ViewGroup.LayoutParams.WRAP_CONTENT);
            }
            return this;
        }

        boolean isShowing() {
            return d.isShowing();
        }

        void dismiss() {
            d.dismiss();
        }
    }

    // ------------------------------------------------------------------
    // Window

    /** Edge to edge, with bars that match the light or dark scheme. */
    static void setupWindow(Activity a) {
        init(a);
        Window w = a.getWindow();
        if (Build.VERSION.SDK_INT >= 30) {
            w.setDecorFitsSystemWindows(false);
        } else {
            int flags = View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
            if (!dark) flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            w.getDecorView().setSystemUiVisibility(flags);
        }
        if (Build.VERSION.SDK_INT < 35) {
            w.setStatusBarColor(0x00000000);
            w.setNavigationBarColor(alpha(SURFACE, 0.8f));
        }
        w.getDecorView().setBackgroundColor(SURFACE);
    }

    /**
     * Pads {@code v} by the system bars (and the keyboard) on top of the
     * padding it already has, so nothing hides behind them.
     */
    static void padForInsets(View v) {
        final int l = v.getPaddingLeft(), t = v.getPaddingTop(), r = v.getPaddingRight(), b = v.getPaddingBottom();
        v.setOnApplyWindowInsetsListener((view, insets) -> {
            int il, it, ir, ib;
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets i = insets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                il = i.left;
                it = i.top;
                ir = i.right;
                ib = i.bottom;
            } else {
                il = insets.getSystemWindowInsetLeft();
                it = insets.getSystemWindowInsetTop();
                ir = insets.getSystemWindowInsetRight();
                ib = insets.getSystemWindowInsetBottom();
            }
            view.setPadding(l + il, t + it, r + ir, b + ib);
            return insets;
        });
    }
}
