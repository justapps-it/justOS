package dev.justos.connect;

import android.app.Activity;
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import java.util.List;

/** Device name, notification mirroring, paired PCs and About. */
public final class SettingsActivity extends Activity {
    private Prefs prefs;
    private EditText name;
    private Switch mirror;
    private TextView accessState;
    private LinearLayout pairedList;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = Prefs.get(this);
        Ui.setupWindow(this);

        LinearLayout root = Ui.column(this);
        int pad = Ui.dp(this, 16);
        root.setPadding(pad, Ui.dp(this, 8), pad, Ui.dp(this, 24));
        root.addView(Ui.topBar(this, getString(R.string.settings), true), Ui.matchWrap());

        // Device name.
        root.addView(Ui.section(this, R.string.settings_device_name));
        LinearLayout nameCard = Ui.card(this);
        name = Ui.input(this, android.os.Build.MODEL, 0);
        name.setText(prefs.customName());
        nameCard.addView(name, Ui.matchWrap());
        TextView nameHint = Ui.text(this, getString(R.string.settings_device_name_hint), 12, Ui.ON_VAR, false);
        nameHint.setPadding(Ui.dp(this, 16), Ui.dp(this, 6), Ui.dp(this, 16), 0);
        nameCard.addView(nameHint);
        root.addView(nameCard);

        // Notification mirroring (only in the full build: see build.sh).
        root.addView(Ui.section(this, R.string.settings_notifications));
        if (!hasListener()) {
            LinearLayout lite = Ui.card(this, Ui.SURF_LOW);
            TextView liteText = Ui.body(this, getString(R.string.settings_notif_lite));
            liteText.setLineSpacing(0, 1.3f);
            lite.addView(liteText);
            root.addView(lite);
        } else {
        mirror = Ui.toggle(this);
        LinearLayout.LayoutParams mlp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        mlp.leftMargin = Ui.dp(this, 12);
        mlp.rightMargin = Ui.dp(this, 12);
        mirror.setLayoutParams(mlp);
        mirror.setChecked(prefs.mirrorNotifications());
        mirror.setOnCheckedChangeListener((b, on) -> {
            prefs.setMirrorNotifications(on);
            if (on && !hasNotificationAccess()) openNotificationAccess();
        });
        LinearLayout mirrorItem = Ui.listItem(this, R.drawable.ic_bell, getString(R.string.settings_mirror), "",
                mirror, 0, 2, v -> mirror.toggle());
        accessState = (TextView) ((LinearLayout) mirrorItem.getChildAt(1)).getChildAt(1);
        root.addView(mirrorItem);
        ImageView open = Ui.icon(this, R.drawable.ic_open, Ui.ON_VAR, 20);
        LinearLayout.LayoutParams olp = (LinearLayout.LayoutParams) open.getLayoutParams();
        olp.rightMargin = Ui.dp(this, 12);
        open.setLayoutParams(olp);
        root.addView(Ui.listItem(this, R.drawable.ic_check, getString(R.string.settings_open_access), null,
                open, 1, 2, v -> openNotificationAccess()));
        }

        // Paired computers.
        root.addView(Ui.section(this, R.string.settings_paired));
        pairedList = Ui.column(this);
        root.addView(pairedList, Ui.matchWrap());

        // About.
        root.addView(Ui.section(this, R.string.settings_about));
        LinearLayout about = Ui.card(this);
        LinearLayout head = Ui.row(this);
        ImageView logo = Ui.logo(this, 56);
        LinearLayout.LayoutParams llp = (LinearLayout.LayoutParams) logo.getLayoutParams();
        llp.rightMargin = Ui.dp(this, 16);
        head.addView(logo, llp);
        LinearLayout texts = Ui.column(this);
        texts.addView(Ui.titleLarge(this, getString(R.string.app_name)));
        TextView version = Ui.body(this, getString(R.string.about_version, versionName()));
        version.setPadding(0, Ui.dp(this, 4), 0, 0);
        texts.addView(version);
        head.addView(texts, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        about.addView(head);
        TextView aboutText = Ui.body(this, getString(R.string.about_text));
        aboutText.setLineSpacing(0, 1.3f);
        aboutText.setPadding(0, Ui.dp(this, 16), 0, Ui.dp(this, 8));
        about.addView(aboutText);
        Button site = Ui.button(this, R.string.about_site, Ui.TONAL, R.drawable.ic_open);
        site.setOnClickListener(v -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://justos.dev")));
            } catch (RuntimeException ignored) {
                // No browser.
            }
        });
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        slp.gravity = Gravity.START;
        about.addView(site, slp);
        root.addView(about);

        ScrollView scroll = new ScrollView(this);
        scroll.addView(root);
        scroll.setClipToPadding(false);
        Ui.padForInsets(scroll);
        setContentView(scroll);
    }

    private String versionName() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "";
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (accessState != null) {
            boolean ok = hasNotificationAccess();
            accessState.setText(ok ? R.string.settings_access_on : R.string.settings_access_off);
        }
        renderPaired();
    }

    @Override
    protected void onPause() {
        prefs.setDeviceName(name.getText().toString());
        super.onPause();
    }

    /**
     * Whether this build declares the notification listener. The one for
     * downloading leaves it out: Android blocks an app from the browser
     * that declares one (Play Protect's fraud protection).
     */
    private boolean hasListener() {
        try {
            getPackageManager().getServiceInfo(new ComponentName(this, NotifyListener.class), PackageManager.MATCH_DISABLED_COMPONENTS);
            return true;
        } catch (PackageManager.NameNotFoundException e) {
            return false;
        }
    }

    private boolean hasNotificationAccess() {
        String flat = Settings.Secure.getString(getContentResolver(), "enabled_notification_listeners");
        if (flat == null) return false;
        ComponentName me = new ComponentName(this, NotifyListener.class);
        for (String s : flat.split(":")) {
            ComponentName c = ComponentName.unflattenFromString(s);
            if (me.equals(c)) return true;
        }
        return false;
    }

    private void openNotificationAccess() {
        Intent i;
        if (Build.VERSION.SDK_INT >= 30) {
            i = new Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                    .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME,
                            new ComponentName(this, NotifyListener.class).flattenToString());
        } else {
            i = new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS);
        }
        try {
            startActivity(i);
        } catch (RuntimeException e) {
            startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS));
        }
    }

    private void renderPaired() {
        pairedList.removeAllViews();
        List<String[]> pcs = prefs.paired();
        if (pcs.isEmpty()) {
            LinearLayout empty = Ui.card(this, Ui.SURF_LOW);
            empty.addView(Ui.body(this, getString(R.string.settings_paired_none)));
            pairedList.addView(empty);
            return;
        }
        int n = pcs.size(), i = 0;
        for (String[] pc : pcs) {
            ImageView forget = Ui.iconButton(this, R.drawable.ic_delete, R.string.action_forget, false);
            forget.setImageTintList(android.content.res.ColorStateList.valueOf(Ui.ERROR));
            forget.setOnClickListener(v -> Ui.dialog(this)
                    .icon(R.drawable.ic_delete)
                    .title(getString(R.string.forget_title, pc[1]))
                    .message(R.string.forget_message)
                    .negative(R.string.cancel, null)
                    .positive(R.string.action_forget, () -> {
                        if (pc[0].equals(ConnectService.pcId()) && ConnectService.state() != ConnectService.State.IDLE) {
                            ConnectService.disconnect(this);
                        }
                        prefs.forgetToken(pc[0]);
                        renderPaired();
                    })
                    .show());
            pairedList.addView(Ui.listItem(this, R.drawable.ic_computer, pc[1], pc[0], forget, i++, n, null));
        }
    }
}
