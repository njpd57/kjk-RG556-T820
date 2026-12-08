package com.kjk.android;

import android.content.Context;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.io.IOException;

/** The switches in the app's optional {@code kjk.env} file (crates/android). */
final class Overrides {
    private Overrides() {}

    static int number(Context context, String name, int fallback) {
        File folder = context.getExternalFilesDir(null);
        if (folder == null) {
            return fallback;
        }
        try (BufferedReader lines = new BufferedReader(
                new FileReader(new File(folder, "kjk.env")))) {
            String line;
            while ((line = lines.readLine()) != null) {
                String[] parts = line.split("=", 2);
                if (parts.length == 2 && parts[0].trim().equals(name)) {
                    return Integer.parseInt(parts[1].trim());
                }
            }
        } catch (IOException | NumberFormatException error) {
            return fallback;
        }
        return fallback;
    }
}
