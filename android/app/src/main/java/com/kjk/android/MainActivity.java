package com.kjk.android;

import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Matrix;
import android.net.Uri;
import android.os.Bundle;
import android.os.Process;
import android.util.DisplayMetrics;
import android.util.Log;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.WindowManager;

import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;

import com.google.androidgamesdk.GameActivity;

/**
 * The game's activity. The game itself is native (crates/android). The game
 * calls {@link #restartApp}, {@link #pickGame} and {@link #openUrl} by name
 * (crates/game/src/android.rs).
 */
public class MainActivity extends GameActivity {
    static final String BACK_TO_MENU = "com.kjk.android.BACK_TO_MENU";
    static final String NOTICE = "com.kjk.android.NOTICE";
    private static final int PICK_GAME = 1;
    private static final String PICKING = "picking";

    /** The height the game draws at. Android scales it up to the screen. */
    private static final int DRAW_HEIGHT = 480;

    private Controllers controllers;
    /** The surface's share of the screen's size, 1 when they are equal. */
    private float drawScale = 1;
    /** The game whose folder the picker is choosing. */
    private String picking;

    @Override
    protected void onCreate(Bundle saved) {
        // Before `super.onCreate`, which starts the native thread.
        String notice = getIntent().getStringExtra(NOTICE);
        DisplayMetrics screen = new DisplayMetrics();
        getWindowManager().getDefaultDisplay().getRealMetrics(screen);
        int longSide = Math.max(screen.widthPixels, screen.heightPixels);
        int shortSide = Math.min(screen.widthPixels, screen.heightPixels);
        int wanted = Overrides.number(this, "KJK_HEIGHT", DRAW_HEIGHT);
        int width = 0;
        int height = 0;
        if (wanted > 0 && wanted < shortSide) {
            height = wanted;
            width = Math.round((float) longSide * wanted / shortSide);
            drawScale = (float) wanted / shortSide;
        }
        Native.start(getIntent().getBooleanExtra(BACK_TO_MENU, false),
                notice == null ? "" : notice, width, height, drawScale);
        super.onCreate(saved);
        if (height > 0) {
            mSurfaceView.getHolder().setFixedSize(width, height);
        }
        if (saved != null) {
            picking = saved.getString(PICKING);
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        controllers = new Controllers(this);
        controllers.start();
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putString(PICKING, picking);
    }

    @Override
    protected void onDestroy() {
        controllers.stop();
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            WindowInsetsControllerCompat bars =
                    WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
            bars.setSystemBarsBehavior(
                    WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            bars.hide(WindowInsetsCompat.Type.systemBars());
        }
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (controllers.key(event)) {
            return true;
        }
        // The system's Back is Escape, which the game's screens go back on.
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            return super.dispatchKeyEvent(new KeyEvent(event.getDownTime(), event.getEventTime(),
                    event.getAction(), KeyEvent.KEYCODE_ESCAPE, event.getRepeatCount()));
        }
        return super.dispatchKeyEvent(event);
    }

    /** The game reads touches in its surface's pixels, not the screen's. */
    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        if (drawScale == 1) {
            return super.dispatchTouchEvent(event);
        }
        MotionEvent scaled = MotionEvent.obtain(event);
        Matrix matrix = new Matrix();
        matrix.setScale(drawScale, drawScale);
        scaled.transform(matrix);
        boolean handled = super.dispatchTouchEvent(scaled);
        scaled.recycle();
        return handled;
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return controllers.motion(event) || super.dispatchGenericMotionEvent(event);
    }

    /** Ends the game's process and starts it again. Called by the game. */
    public void restartApp(boolean backToMenu, String notice) {
        Intent restart = new Intent(this, RestartActivity.class)
                .putExtra(RestartActivity.GAME_PROCESS, Process.myPid())
                .putExtra(BACK_TO_MENU, backToMenu)
                .putExtra(NOTICE, notice)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(restart);
    }

    /** Chooses {@code game}'s folder, then copies it. Called by the game. */
    public void pickGame(String game) {
        runOnUiThread(() -> {
            picking = game;
            try {
                startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), PICK_GAME);
            } catch (ActivityNotFoundException error) {
                Native.copyDone(game, "", "this device has no folder picker");
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK_GAME || result != RESULT_OK || data == null || picking == null) {
            return;
        }
        Uri tree = data.getData();
        String game = picking;
        new Thread(() -> GameCopy.run(getApplicationContext(), tree, game), "game copy").start();
    }

    /** Opens a web page. Called by the game. */
    public void openUrl(String url) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
        } catch (ActivityNotFoundException error) {
            Log.w("kjk", "nothing opens " + url);
        }
    }
}
