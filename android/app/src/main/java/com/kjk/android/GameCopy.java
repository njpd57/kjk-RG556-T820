package com.kjk.android;

import android.content.ContentResolver;
import android.content.Context;
import android.net.Uri;
import android.provider.DocumentsContract;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

/**
 * A game's folder, chosen with the system's picker, copied into the app's
 * storage. The game opens its files by path, and the picker gives none.
 */
final class GameCopy {
    private static final class Entry {
        final Uri uri;
        final File target;
        final long size;

        Entry(Uri uri, File target, long size) {
            this.uri = uri;
            this.target = target;
            this.size = size;
        }
    }

    /** How much room is left alone beyond the copy itself. */
    private static final long SPARE = 512L << 20;

    private GameCopy() {}

    /** Copies {@code tree} to games/{@code game}. Runs on the caller's thread. */
    static void run(Context context, Uri tree, String game) {
        File games = new File(context.getExternalFilesDir(null), "games");
        File target = new File(games, game);
        File part = new File(games, game + ".part");
        try {
            Native.copyProgress(game, 0, 1, "the folder's list");
            List<Entry> entries = new ArrayList<>();
            delete(part);
            list(context.getContentResolver(), tree,
                    DocumentsContract.getTreeDocumentId(tree), part, entries);
            long total = 0;
            for (Entry entry : entries) {
                total += entry.size;
            }
            games.mkdirs();
            if (games.getUsableSpace() < total + SPARE) {
                throw new IOException(String.format("it needs %.1f GB and %.1f GB are free",
                        total / 1e9, games.getUsableSpace() / 1e9));
            }
            copy(context.getContentResolver(), game, entries, total);
            delete(target);
            if (!part.renameTo(target)) {
                throw new IOException("the copy could not be moved into place");
            }
            Native.copyDone(game, target.getAbsolutePath(), "");
        } catch (IOException | RuntimeException error) {
            delete(part);
            Native.copyDone(game, "", String.valueOf(error.getMessage()));
        }
    }

    private static void list(ContentResolver resolver, Uri tree, String folder, File target,
            List<Entry> entries) throws IOException {
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, folder);
        String[] columns = {
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE,
                DocumentsContract.Document.COLUMN_SIZE,
        };
        try (android.database.Cursor cursor = resolver.query(children, columns, null, null, null)) {
            if (cursor == null) {
                throw new IOException("the folder could not be read");
            }
            while (cursor.moveToNext()) {
                String id = cursor.getString(0);
                String name = cursor.getString(1);
                // A name with a path in it would leave the target folder.
                if (name == null || name.equals(".") || name.equals("..") || name.contains("/")) {
                    continue;
                }
                File child = new File(target, name);
                if (DocumentsContract.Document.MIME_TYPE_DIR.equals(cursor.getString(2))) {
                    list(resolver, tree, id, child, entries);
                } else {
                    entries.add(new Entry(DocumentsContract.buildDocumentUriUsingTree(tree, id),
                            child, cursor.getLong(3)));
                }
            }
        }
    }

    private static void copy(ContentResolver resolver, String game, List<Entry> entries,
            long total) throws IOException {
        byte[] buffer = new byte[1 << 20];
        long done = 0;
        long told = 0;
        for (Entry entry : entries) {
            entry.target.getParentFile().mkdirs();
            Native.copyProgress(game, done, total, entry.target.getName());
            try (InputStream in = resolver.openInputStream(entry.uri);
                    OutputStream out = new FileOutputStream(entry.target)) {
                if (in == null) {
                    throw new IOException(entry.target.getName() + " could not be read");
                }
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                    done += read;
                    if (done - told >= (64L << 20)) {
                        told = done;
                        Native.copyProgress(game, done, total, entry.target.getName());
                    }
                }
            }
        }
    }

    private static void delete(File file) {
        File[] children = file.listFiles();
        if (children != null) {
            for (File child : children) {
                delete(child);
            }
        }
        file.delete();
    }
}
