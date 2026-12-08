package com.kjk.android;

import android.content.Intent;
import android.os.Bundle;
import android.os.Process;

/**
 * Runs in a process of its own: ends the game's process, starts the game
 * again, and ends itself. The game cannot be run twice in one process.
 */
public class RestartActivity extends androidx.appcompat.app.AppCompatActivity {
    static final String GAME_PROCESS = "com.kjk.android.GAME_PROCESS";

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Process.killProcess(getIntent().getIntExtra(GAME_PROCESS, -1));
        Intent game = new Intent(this, MainActivity.class)
                .putExtras(getIntent())
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        startActivity(game);
        finish();
        Runtime.getRuntime().exit(0);
    }
}
