package dev.justos.connect;

import android.app.Activity;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.lang.ref.WeakReference;

/** Find my phone: a big Stop button while the phone rings. */
public final class RingActivity extends Activity {
    private static WeakReference<RingActivity> current;

    /** Closes the ring screen if it is open (the ring stopped). */
    static void closeAll() {
        RingActivity a = current == null ? null : current.get();
        if (a != null) a.finish();
    }

    @Override
    @SuppressWarnings("deprecation")
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true);
            setTurnScreenOn(true);
        } else {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON);
        }
        Ui.setupWindow(this);
        current = new WeakReference<>(this);

        LinearLayout root = Ui.column(this);
        root.setGravity(Gravity.CENTER);
        int pad = Ui.dp(this, 32);
        root.setPadding(pad, pad, pad, pad);
        android.widget.FrameLayout badge = Ui.badge(this, R.drawable.ic_phone, Ui.PRIM_C, Ui.ON_PRIM_C, 96);
        LinearLayout.LayoutParams blp = (LinearLayout.LayoutParams) badge.getLayoutParams();
        blp.bottomMargin = Ui.dp(this, 32);
        root.addView(badge, blp);
        TextView title = Ui.headline(this, getString(R.string.ring_title));
        title.setTextSize(32);
        title.setGravity(Gravity.CENTER);
        root.addView(title);
        String name = ConnectService.pcName();
        TextView text = Ui.text(this, getString(R.string.ring_text, name == null ? "" : name), 16, Ui.ON_VAR, false);
        text.setGravity(Gravity.CENTER);
        text.setPadding(0, Ui.dp(this, 12), 0, Ui.dp(this, 40));
        root.addView(text);
        Button stop = Ui.button(this, R.string.action_stop, Ui.PRIMARY);
        stop.setTextSize(20);
        stop.setBackground(Ui.pressable(Ui.PRIM, Ui.rounded(Ui.PRIM, Ui.dp(this, 40)), Ui.ON_PRIM));
        stop.setOnClickListener(v -> {
            ConnectService.stopRinging(this);
            finish();
        });
        root.addView(stop, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, Ui.dp(this, 88)));
        Ui.padForInsets(root);
        setContentView(root);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (!ConnectService.isRinging()) finish();
    }

    @Override
    protected void onDestroy() {
        if (current != null && current.get() == this) current = null;
        super.onDestroy();
    }
}
