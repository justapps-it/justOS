package dev.justos.connect;

import android.Manifest;
import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.text.InputFilter;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.util.LinkedHashMap;
import java.util.Map;

/** Home: the computers nearby, the connected one and what to do with it. */
public final class MainActivity extends Activity implements ConnectService.Listener {
    private Prefs prefs;
    private LinearLayout statusBox;
    private LinearLayout foundList;
    private ProgressBar scanning;
    private ImageView rescan;
    private final Map<String, Discovery.Found> found = new LinkedHashMap<>();
    private Ui.M3Dialog pairDialog;
    private boolean autoTried;
    private boolean visible;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = Prefs.get(this);
        Ui.setupWindow(this);

        LinearLayout root = Ui.column(this);
        int pad = Ui.dp(this, 16);
        root.setPadding(pad, Ui.dp(this, 8), pad, Ui.dp(this, 24));

        // Top bar: the mark and settings.
        LinearLayout bar = Ui.row(this);
        bar.setMinimumHeight(Ui.dp(this, 64));
        ImageView logo = Ui.logo(this, 40);
        LinearLayout.LayoutParams llp = (LinearLayout.LayoutParams) logo.getLayoutParams();
        llp.leftMargin = Ui.dp(this, 4);
        bar.addView(logo, llp);
        bar.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        ImageView settings = Ui.iconButton(this, R.drawable.ic_settings, R.string.settings, false);
        settings.setOnClickListener(v -> startActivity(new Intent(this, SettingsActivity.class)));
        bar.addView(settings);
        root.addView(bar, Ui.matchWrap());

        // Large title.
        TextView title = Ui.headline(this, getString(R.string.app_name));
        title.setTextSize(32);
        title.setPadding(Ui.dp(this, 4), Ui.dp(this, 16), Ui.dp(this, 4), Ui.dp(this, 6));
        root.addView(title);
        TextView sub = Ui.body(this, getString(R.string.home_subtitle));
        sub.setTextSize(15);
        sub.setPadding(Ui.dp(this, 4), 0, Ui.dp(this, 4), Ui.dp(this, 8));
        root.addView(sub);

        statusBox = Ui.column(this);
        root.addView(statusBox, Ui.matchWrap());

        // Computers on the network.
        LinearLayout foundHeader = Ui.row(this);
        TextView label = Ui.section(this, R.string.home_found);
        foundHeader.addView(label, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        scanning = Ui.spinner(this, 20);
        LinearLayout.LayoutParams slp = (LinearLayout.LayoutParams) scanning.getLayoutParams();
        slp.topMargin = Ui.dp(this, 10);
        slp.rightMargin = Ui.dp(this, 14);
        foundHeader.addView(scanning, slp);
        rescan = Ui.iconButton(this, R.drawable.ic_refresh, R.string.home_rescan, false);
        rescan.setOnClickListener(v -> scan());
        LinearLayout.LayoutParams rlp = (LinearLayout.LayoutParams) rescan.getLayoutParams();
        rlp.topMargin = Ui.dp(this, 10);
        foundHeader.addView(rescan, rlp);
        root.addView(foundHeader, Ui.matchWrap());

        foundList = Ui.column(this);
        root.addView(foundList, Ui.matchWrap());

        Button byIp = Ui.button(this, R.string.home_connect_ip, Ui.OUTLINED, R.drawable.ic_add);
        byIp.setOnClickListener(v -> askIp());
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        blp.topMargin = Ui.dp(this, 12);
        blp.gravity = Gravity.CENTER_HORIZONTAL;
        root.addView(byIp, blp);

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(root);
        scroll.setClipToPadding(false);
        Ui.padForInsets(scroll);
        setContentView(scroll);

        askPermissions();
        scan();
    }

    private void askPermissions() {
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        } else if (Build.VERSION.SDK_INT < 29
                && checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.WRITE_EXTERNAL_STORAGE}, 2);
        }
    }

    @Override
    protected void onStart() {
        super.onStart();
        visible = true;
        ConnectService.addListener(this);
        render();
        renderFound();
    }

    @Override
    protected void onStop() {
        visible = false;
        ConnectService.removeListener(this);
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        if (pairDialog != null) pairDialog.dismiss();
        super.onDestroy();
    }

    // ------------------------------------------------------------------
    // Discovery

    private void scan() {
        scanning.setVisibility(View.VISIBLE);
        rescan.setVisibility(View.GONE);
        found.clear();
        renderFound();
        Discovery.scan(this, 3000, new Discovery.Callback() {
            @Override
            public void onFound(Discovery.Found f) {
                found.put(f.id, f);
                renderFound();
                maybeAutoConnect(f);
            }

            @Override
            public void onDone() {
                if (isDestroyed()) return;
                scanning.setVisibility(View.GONE);
                rescan.setVisibility(View.VISIBLE);
                renderFound();
            }
        });
    }

    /** Reconnects to the last computer by itself when it shows up. */
    private void maybeAutoConnect(Discovery.Found f) {
        if (autoTried || ConnectService.state() != ConnectService.State.IDLE) return;
        if (!prefs.autoConnect() || !f.id.equals(prefs.lastPcId()) || !prefs.isPaired(f.id)) return;
        autoTried = true;
        ConnectService.connect(this, f.host, f.port, f.id, f.name);
    }

    private void renderFound() {
        foundList.removeAllViews();
        int n = found.size(), i = 0;
        for (Discovery.Found f : found.values()) {
            LinearLayout trailing = Ui.row(this);
            if (prefs.isPaired(f.id)) trailing.addView(Ui.chip(this, getString(R.string.badge_paired)));
            trailing.addView(Ui.icon(this, R.drawable.ic_chevron, Ui.ON_VAR, 20));
            trailing.setPadding(0, 0, Ui.dp(this, 8), 0);
            foundList.addView(Ui.listItem(this, R.drawable.ic_computer, f.name, f.host, trailing, i++, n,
                    v -> ConnectService.connect(this, f.host, f.port, f.id, f.name)));
        }
        if (found.isEmpty()) {
            boolean busy = scanning.getVisibility() == View.VISIBLE;
            LinearLayout empty = Ui.card(this, Ui.SURF_LOW);
            empty.setGravity(Gravity.CENTER_HORIZONTAL);
            empty.setPadding(Ui.dp(this, 24), Ui.dp(this, 28), Ui.dp(this, 24), Ui.dp(this, 28));
            empty.addView(Ui.icon(this, R.drawable.ic_devices, Ui.ON_VAR, 32));
            TextView t = Ui.body(this, getString(busy ? R.string.home_searching : R.string.home_none_found));
            t.setGravity(Gravity.CENTER);
            t.setPadding(0, Ui.dp(this, 12), 0, 0);
            empty.addView(t, Ui.matchWrap());
            foundList.addView(empty);
        }
    }

    private void askIp() {
        EditText ip = Ui.input(this, getString(R.string.ip_hint), InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        String last = prefs.lastHost();
        if (last != null) ip.setText(last);
        Ui.dialog(this)
                .icon(R.drawable.ic_computer)
                .title(R.string.home_connect_ip)
                .view(ip)
                .negative(R.string.cancel, null)
                .positive(R.string.connect, () -> {
                    String s = ip.getText().toString().trim();
                    int port = Protocol.PORT;
                    int colon = s.lastIndexOf(':');
                    if (colon > 0 && s.indexOf(':') == colon) {
                        try {
                            port = Integer.parseInt(s.substring(colon + 1));
                        } catch (NumberFormatException ignored) {
                        }
                        s = s.substring(0, colon);
                    }
                    if (!s.isEmpty()) ConnectService.connect(this, s, port, null, null);
                })
                .show();
        ip.requestFocus();
    }

    // ------------------------------------------------------------------
    // The connected computer

    private void render() {
        statusBox.removeAllViews();
        ConnectService.State s = ConnectService.state();
        updatePairDialog(s);
        if (s == ConnectService.State.IDLE) return;
        boolean connected = s == ConnectService.State.CONNECTED;

        statusBox.addView(Ui.section(this, R.string.home_connected));

        // The hero card: the computer and its state.
        LinearLayout card = Ui.card(this, Ui.PRIM_C);
        LinearLayout line = Ui.row(this);
        FrameLayout badge = Ui.badge(this, R.drawable.ic_computer, Ui.PRIM, Ui.ON_PRIM, 48);
        LinearLayout.LayoutParams blp = (LinearLayout.LayoutParams) badge.getLayoutParams();
        blp.rightMargin = Ui.dp(this, 16);
        line.addView(badge, blp);
        LinearLayout texts = Ui.column(this);
        String name = ConnectService.pcName();
        TextView nameView = Ui.text(this, name == null ? "" : name, 22, Ui.ON_PRIM_C, false);
        nameView.setSingleLine(true);
        nameView.setEllipsize(android.text.TextUtils.TruncateAt.END);
        texts.addView(nameView);

        String status;
        switch (s) {
            case CONNECTED:
                int w = ConnectService.screenW(), h = ConnectService.screenH();
                status = w > 0 ? getString(R.string.status_connected_size, w, h) : getString(R.string.status_connected);
                break;
            case PAIRING:
                status = getString(R.string.status_pairing);
                break;
            case RECONNECTING:
                status = getString(R.string.status_reconnecting);
                break;
            default:
                status = getString(R.string.status_connecting);
                break;
        }
        LinearLayout statusLine = Ui.row(this);
        statusLine.setPadding(0, Ui.dp(this, 6), 0, 0);
        if (connected) {
            View dot = new View(this);
            dot.setBackground(Ui.rounded(Ui.SUCCESS, Ui.dp(this, 4)));
            LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(Ui.dp(this, 8), Ui.dp(this, 8));
            dlp.rightMargin = Ui.dp(this, 8);
            statusLine.addView(dot, dlp);
        } else {
            ProgressBar p = Ui.spinner(this, 14);
            p.setIndeterminateTintList(android.content.res.ColorStateList.valueOf(Ui.ON_PRIM_C));
            LinearLayout.LayoutParams plp = (LinearLayout.LayoutParams) p.getLayoutParams();
            plp.rightMargin = Ui.dp(this, 8);
            statusLine.addView(p, plp);
        }
        statusLine.addView(Ui.text(this, status, 14, Ui.alpha(Ui.ON_PRIM_C, 0.8f), false));
        texts.addView(statusLine);
        String host = ConnectService.host();
        if (host != null) {
            TextView hv = Ui.text(this, host, 13, Ui.alpha(Ui.ON_PRIM_C, 0.65f), false);
            hv.setPadding(0, Ui.dp(this, 4), 0, 0);
            texts.addView(hv);
        }
        line.addView(texts, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        card.addView(line);

        if (!connected) {
            Button cancel = Ui.button(this, R.string.cancel, Ui.TEXT_BTN);
            cancel.setTextColor(Ui.ON_PRIM_C);
            cancel.setOnClickListener(v -> ConnectService.disconnect(this));
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            clp.gravity = Gravity.END;
            clp.topMargin = Ui.dp(this, 8);
            card.addView(cancel, clp);
        }
        LinearLayout.LayoutParams cardLp = Ui.matchWrap();
        cardLp.bottomMargin = Ui.dp(this, 8);
        statusBox.addView(card, cardLp);
        if (!connected) return;

        // What to do with it.
        statusBox.addView(Ui.grid(this,
                Ui.tile(this, R.drawable.ic_touchpad, getString(R.string.action_trackpad), true,
                        v -> startActivity(new Intent(this, TrackpadActivity.class))),
                Ui.tile(this, R.drawable.ic_screen, getString(R.string.action_screen), false,
                        v -> startActivity(new Intent(this, ScreenActivity.class))),
                Ui.tile(this, R.drawable.ic_file_send, getString(R.string.action_send_files), false,
                        v -> startActivity(new Intent(this, SendActivity.class))),
                Ui.tile(this, R.drawable.ic_keyboard, getString(R.string.action_keyboard), false,
                        v -> startActivity(new Intent(this, TrackpadActivity.class).putExtra(TrackpadActivity.EXTRA_KEYBOARD, true))),
                Ui.tile(this, R.drawable.ic_clipboard, getString(R.string.action_send_clipboard), false,
                        v -> sendClipboard())), Ui.matchWrap());

        LinearLayout more = Ui.row(this);
        more.setGravity(Gravity.CENTER_VERTICAL | Gravity.END);
        Button forget = Ui.button(this, R.string.action_forget, Ui.TEXT_BTN, R.drawable.ic_delete);
        forget.setTextColor(Ui.ERROR);
        forget.getCompoundDrawablesRelative()[0].setTint(Ui.ERROR);
        forget.setOnClickListener(v -> confirmForget());
        more.addView(forget);
        Button disc = Ui.button(this, R.string.action_disconnect, Ui.TONAL, R.drawable.ic_power);
        disc.setOnClickListener(v -> ConnectService.disconnect(this));
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        dlp.leftMargin = Ui.dp(this, 8);
        more.addView(disc, dlp);
        statusBox.addView(more, Ui.margins(this, 4, 0));
    }

    /** Sends the phone's clipboard (only readable while we are in the foreground). */
    private void sendClipboard() {
        ClipboardManager cm = getSystemService(ClipboardManager.class);
        ClipData clip = cm.getPrimaryClip();
        CharSequence text = clip != null && clip.getItemCount() > 0 ? clip.getItemAt(0).coerceToText(this) : null;
        if (text == null || text.length() == 0) {
            Toast.makeText(this, R.string.toast_clipboard_empty, Toast.LENGTH_SHORT).show();
            return;
        }
        boolean ok = ConnectService.send(Protocol.CLIP, Protocol.utf8(text.toString()));
        Toast.makeText(this, ok ? R.string.toast_clipboard_sent : R.string.toast_not_connected, Toast.LENGTH_SHORT).show();
    }

    private void confirmForget() {
        String id = ConnectService.pcId();
        String name = ConnectService.pcName();
        Ui.dialog(this)
                .icon(R.drawable.ic_delete)
                .title(getString(R.string.forget_title, name))
                .message(R.string.forget_message)
                .negative(R.string.cancel, null)
                .positive(R.string.action_forget, () -> {
                    ConnectService.disconnect(this);
                    if (id != null) prefs.forgetToken(id);
                    renderFound();
                })
                .show();
    }

    // ------------------------------------------------------------------
    // Pairing

    private void updatePairDialog(ConnectService.State s) {
        if (s == ConnectService.State.PAIRING) {
            if (pairDialog == null || !pairDialog.isShowing()) showPairDialog();
        } else if (pairDialog != null) {
            pairDialog.dismiss();
            pairDialog = null;
        }
    }

    private void showPairDialog() {
        EditText code = Ui.input(this, getString(R.string.pair_hint), InputType.TYPE_CLASS_NUMBER);
        code.setFilters(new InputFilter[] {new InputFilter.LengthFilter(6)});
        code.setGravity(Gravity.CENTER);
        code.setTextSize(28);
        code.setLetterSpacing(0.3f);
        String name = ConnectService.pcName();
        pairDialog = Ui.dialog(this)
                .icon(R.drawable.ic_devices)
                .title(R.string.pair_title)
                .message(getString(R.string.pair_message, name == null ? "" : name))
                .view(code)
                .cancelable(false)
                .negative(R.string.cancel, () -> {
                    ConnectService.cancelPairing();
                    pairDialog = null;
                })
                .positive(R.string.pair, () -> {
                    String c = code.getText().toString().trim();
                    if (c.isEmpty()) ConnectService.cancelPairing();
                    else ConnectService.submitCode(c);
                    pairDialog = null;
                })
                .show();
        code.requestFocus();
        if (pairDialog.d.getWindow() != null) {
            pairDialog.d.getWindow().setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
        }
    }

    // ------------------------------------------------------------------
    // ConnectService.Listener

    @Override
    public void onStateChanged() {
        if (visible) render();
    }

    @Override
    public void onNotice(String text) {
        Toast.makeText(this, text, Toast.LENGTH_SHORT).show();
    }

    @Override
    public void onDenied(String reason, String pcName) {
        if (isFinishing() || isDestroyed()) return;
        boolean code = "code".equals(reason);
        String name = pcName == null ? "" : pcName;
        Ui.dialog(this)
                .title(code ? R.string.denied_code_title : R.string.denied_auth_title)
                .message(code ? getString(R.string.denied_code_message) : getString(R.string.denied_auth_message, name))
                .negative(R.string.cancel, null)
                .positive(code ? R.string.try_again : R.string.pair_again, this::reconnectAfterDenied)
                .show();
    }

    private void reconnectAfterDenied() {
        String h = ConnectService.host();
        if (h != null) ConnectService.connect(this, h, ConnectService.port(), ConnectService.pcId(), ConnectService.pcName());
    }
}
