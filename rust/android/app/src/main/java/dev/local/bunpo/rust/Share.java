package dev.local.bunpo.rust;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Open Android's share menu with a file of the app (the reports): the user picks where it goes,
 * an app to send it with or one that saves it. The file is copied under its shared name into
 * files/share/, which {@link SharedFiles} serves to the app that was picked.
 * Once the user picks where it goes, its name is left in files/share-result.txt for the app
 * (see {@link Chosen}): a cancelled share leaves nothing.
 */
public class Share {
    static final String RESULT = "share-result.txt";
    private static final String EXTRA_NAME = "dev.local.bunpo.rust.SHARED_NAME";

    /** Told by Android which app the user picked in the share menu. */
    public static class Chosen extends BroadcastReceiver {
        @Override
        public void onReceive(Context ctx, Intent intent) {
            String name = intent.getStringExtra(EXTRA_NAME);
            if (name == null) return;
            try (OutputStream os = new FileOutputStream(new File(ctx.getFilesDir(), RESULT))) {
                os.write(name.getBytes("UTF-8"));
            } catch (Exception e) {
                android.util.Log.w("bunpo", "share result: " + e);
            }
        }
    }

    public static void file(Activity from, String path, String name, String title) {
        try {
            File dir = new File(from.getFilesDir(), SharedFiles.DIR);
            dir.mkdirs();
            File[] old = dir.listFiles();
            if (old != null) for (File f : old) f.delete();
            File out = new File(dir, name);
            try (InputStream in = new FileInputStream(path); OutputStream os = new FileOutputStream(out)) {
                byte[] buf = new byte[16384];
                for (int n; (n = in.read(buf)) > 0; ) os.write(buf, 0, n);
            }
            Uri uri = new Uri.Builder().scheme("content").authority(SharedFiles.AUTHORITY).appendPath(name).build();
            Intent send = new Intent(Intent.ACTION_SEND)
                    .setType(SharedFiles.typeOf(name))
                    .putExtra(Intent.EXTRA_STREAM, uri)
                    .putExtra(Intent.EXTRA_SUBJECT, name)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            // the permission reaches the picked app through the clip data
            send.setClipData(ClipData.newRawUri(name, uri));
            Intent chosen = new Intent(from, Chosen.class).putExtra(EXTRA_NAME, name);
            // mutable: Android adds the picked app to it
            int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            PendingIntent picked = PendingIntent.getBroadcast(from, 7, chosen, flags);
            from.startActivity(Intent.createChooser(send, title, picked.getIntentSender()));
        } catch (Exception e) {
            android.util.Log.w("bunpo", "share failed: " + e);
        }
    }
}
