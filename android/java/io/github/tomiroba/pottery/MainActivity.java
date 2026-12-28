package io.github.tomiroba.pottery;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ComponentName;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;

import java.util.Locale;

/** Thin shell around the game: window, saving, sound and updates. */
public final class MainActivity extends Activity {
    private GameView view;
    private final Sound sound = new Sound();
    private Updater updater;
    private Boolean night;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Window w = getWindow();
        if (Build.VERSION.SDK_INT >= 28) {
            w.getAttributes().layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        final SharedPreferences prefs = getSharedPreferences("game", MODE_PRIVATE);
        final String saved = prefs.getString("save", "");
        dress(saved);
        if (Build.VERSION.SDK_INT >= 31) {
            // The game fades in by itself, from the same colour.
            getSplashScreen().setOnExitAnimationListener(v -> v.remove());
        }
        Native.create(Locale.getDefault().getLanguage(), saved, System.nanoTime());
        view = new GameView(this, new GameView.Listener() {
            @Override
            public void onSave(String text) {
                prefs.edit().putString("save", text).apply();
                runOnUiThread(() -> dress(text));
            }

            @Override public void onCheck() { runOnUiThread(() -> updater.start()); }
            @Override public void onOpen(String url) { runOnUiThread(() -> open(url)); }
        });
        view.cover(getColorOf(night ? R.color.start_night : R.color.start));
        setContentView(view);
        fullscreen();
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::goBack);
        }
        view.run(Native::updatable);
        updater = new Updater(this, new Updater.Listener() {
            private void tell(int state, float progress) {
                view.run(() -> Native.update(state, progress));
            }

            @Override public void onFound(String v) { tell(2, 0); }
            @Override public void onProgress(float p) { tell(2, p); }
            @Override public void onInstalling() { tell(4, 1); }
            @Override public void onUpToDate() { tell(1, 0); }
            @Override public void onFailed() { tell(3, 0); }
        });
        updater.start();
    }

    /** The next start begins in the colour of the theme chosen in the game. */
    private void dress(String save) {
        boolean dark = ("\n" + save).contains("\ndark=1");
        if (night != null && night == dark) return;
        night = dark;
        if (Build.VERSION.SDK_INT >= 31) getSplashScreen().setSplashScreenTheme(dark ? R.style.GameNight : R.style.Game);
    }

    private void open(String url) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
        } catch (ActivityNotFoundException e) {
            // Without a browser there is nothing to open it with.
        }
    }

    /** The icon on the home screen follows the theme. Only once the game is out of sight, because launchers blink. */
    private void dressIcon() {
        PackageManager p = getPackageManager();
        String[] names = {".Light", ".Dark"};
        for (int i = 0; i < 2; i++) {
            // The new one first, so that there is always an icon.
            int k = (night ? 1 : 0) ^ i;
            ComponentName c = new ComponentName(getPackageName(), MainActivity.class.getPackage().getName() + names[k]);
            int state = i == 0 ? PackageManager.COMPONENT_ENABLED_STATE_ENABLED : PackageManager.COMPONENT_ENABLED_STATE_DISABLED;
            int now = p.getComponentEnabledSetting(c);
            boolean on = now == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT ? k == 0 : now == PackageManager.COMPONENT_ENABLED_STATE_ENABLED;
            if (on != (i == 0)) p.setComponentEnabledSetting(c, state, PackageManager.DONT_KILL_APP);
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        dressIcon();
    }

    @SuppressWarnings("deprecation")
    private int getColorOf(int id) {
        return getResources().getColor(id);
    }

    @SuppressWarnings("deprecation")
    private void fullscreen() {
        view.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) fullscreen();
    }

    private void goBack() {
        view.run(() -> {
            if (!Native.back()) runOnUiThread(() -> moveTaskToBack(true));
        });
    }

    @Override
    public void onBackPressed() {
        goBack();
    }

    @Override
    protected void onResume() {
        super.onResume();
        view.onResume();
        view.requestRender();
        sound.resume();
    }

    @Override
    protected void onPause() {
        sound.pause();
        // No frame follows, so the text is stored right here.
        view.queueEvent(() -> {
            Native.suspend();
            view.store();
        });
        view.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (updater != null) updater.release();
        super.onDestroy();
    }
}
