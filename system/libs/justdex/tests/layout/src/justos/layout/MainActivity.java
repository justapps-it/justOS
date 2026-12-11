package justos.layout;

import android.app.Activity;
import android.os.Bundle;
import android.os.Handler;
import android.text.TextUtils;
import android.util.Log;
import android.view.LayoutInflater;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.TextView;

/** A screen read from res/layout/main.xml, with strings, colours and
 *  numbers from res/values. It presses its own button from a timer, logs
 *  what happened and closes (scripts/test-compat.sh reads the log). */
public class MainActivity extends Activity {
    private int count;
    private TextView label;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        setContentView(R.layout.main);
        setTitle(R.string.app_name);
        label = (TextView) findViewById(R.id.label);
        final Button press = (Button) findViewById(R.id.press);
        Log.d("Layout", press.getText() + " " + getString(R.string.hello) + " " + getResources().getInteger(R.integer.limit)
                + " " + Integer.toHexString(getResources().getColor(R.color.accent)) + " " + getResources().getBoolean(R.bool.on));
        ((EditText) findViewById(R.id.name)).setText(R.string.app_name);
        TextView footer = (TextView) LayoutInflater.from(this).inflate(R.layout.footer, null);
        Log.d("Layout", footer.getText() + " " + TextUtils.join(",", getResources().getStringArray(R.array.days)));
        new Handler().postDelayed(new Runnable() {
            @Override
            public void run() {
                pressed(press);
                pressed(press);
                Log.d("Layout", "label " + label.getText());
                finish();
            }
        }, 300);
    }

    /** android:onClick="pressed" in the layout. */
    public void pressed(View v) {
        count++;
        label.setText(getString(R.string.pressed, count));
        if (count >= getResources().getInteger(R.integer.limit)) {
            v.setEnabled(false);
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        Log.d("Layout", "closed after " + count);
    }
}
