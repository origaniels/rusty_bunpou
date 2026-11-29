package dev.local.bunpo.rust;

import android.Manifest;
import android.app.Activity;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Build;

/**
 * Review reminders: one for grammar points, one for word cards, each with its own alarm,
 * notification and channel (so either can be turned off, in the app or in Android's settings).
 * Android needs a component it can wake up when the app isn't running. Called from Rust over
 * JNI (see app/src/android.rs).
 */
public class ReviewReminder extends BroadcastReceiver {
    private static final long WINDOW_MS = 10 * 60 * 1000;

    /** What differs between the two reminders. Grammar keeps the names of the time there was only
     * one, so an alarm armed by an older version still fires. */
    private static final class Kind {
        final String name, action, channel, prefs, fallback;
        final int id;

        Kind(String name, String action, String channel, String prefs, int id, String fallback) {
            this.name = name; this.action = action; this.channel = channel; this.prefs = prefs;
            this.id = id; this.fallback = fallback;
        }
    }

    private static final Kind GRAMMAR = new Kind("grammar", "dev.local.bunpo.rust.REMIND", "reviews",
            "reminder", 1, "Grammar reviews are waiting");
    private static final Kind WORDS = new Kind("words", "dev.local.bunpo.rust.REMIND_WORDS", "word_reviews",
            "reminder_words", 2, "Word reviews are waiting");
    private static final Kind[] KINDS = {GRAMMAR, WORDS};

    private static Kind kind(String name) {
        return "words".equals(name) ? WORDS : GRAMMAR;
    }

    /**
     * Schedule (or replace) the {@code kind} reminder ("grammar" or "words") at {@code atMillis}
     * for {@code count} due reviews. {@code text} and {@code channel} come translated from the app.
     */
    public static void schedule(Context ctx, String kind, long atMillis, int count, String text, String channel) {
        schedule(ctx, kind(kind), atMillis, count, text, channel);
    }

    private static void schedule(Context ctx, Kind k, long atMillis, int count, String text, String channel) {
        ctx.getSharedPreferences(k.prefs, Context.MODE_PRIVATE).edit()
                .putLong("at", atMillis).putInt("count", count)
                .putString("text", text).putString("channel", channel).apply();
        AlarmManager am = ctx.getSystemService(AlarmManager.class);
        // a 10-minute delivery window: punctual enough for a reminder, no exact-alarm permission needed
        am.setWindow(AlarmManager.RTC_WAKEUP, atMillis, WINDOW_MS, alarmIntent(ctx, k));
    }

    public static void cancel(Context ctx, String kind) {
        Kind k = kind(kind);
        ctx.getSharedPreferences(k.prefs, Context.MODE_PRIVATE).edit().clear().apply();
        ctx.getSystemService(AlarmManager.class).cancel(alarmIntent(ctx, k));
        ctx.getSystemService(NotificationManager.class).cancel(k.id);
    }

    /** Clear the reminders shown (the user opened the app). */
    public static void dismiss(Context ctx) {
        for (Kind k : KINDS) ctx.getSystemService(NotificationManager.class).cancel(k.id);
    }

    public static boolean hasPermission(Context ctx) {
        return Build.VERSION.SDK_INT < 33
                || ctx.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED;
    }

    public static void requestPermission(Activity activity) {
        if (!hasPermission(activity)) {
            activity.requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
    }

    private static PendingIntent alarmIntent(Context ctx, Kind k) {
        Intent i = new Intent(ctx, ReviewReminder.class).setAction(k.action);
        return PendingIntent.getBroadcast(ctx, k.id - 1, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    @Override
    public void onReceive(Context ctx, Intent intent) {
        String action = intent.getAction();
        if (Intent.ACTION_BOOT_COMPLETED.equals(action) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(action)) {
            // alarms don't survive a reboot/update: re-arm (or fire right away if it's already past)
            for (Kind k : KINDS) {
                SharedPreferences p = ctx.getSharedPreferences(k.prefs, Context.MODE_PRIVATE);
                long at = p.getLong("at", 0);
                if (at == 0) continue;
                schedule(ctx, k, Math.max(at, System.currentTimeMillis() + 60_000), p.getInt("count", 0),
                        p.getString("text", null), p.getString("channel", null));
            }
            return;
        }
        for (Kind k : KINDS) {
            if (k.action.equals(action)) notify(ctx, k);
        }
    }

    private static void notify(Context ctx, Kind k) {
        SharedPreferences p = ctx.getSharedPreferences(k.prefs, Context.MODE_PRIVATE);
        if (p.getLong("at", 0) == 0 || !hasPermission(ctx)) return;
        NotificationManager nm = ctx.getSystemService(NotificationManager.class);
        String channel = p.getString("channel", k.fallback);
        nm.createNotificationChannel(new NotificationChannel(k.channel, channel, NotificationManager.IMPORTANCE_DEFAULT));
        Intent open = ctx.getPackageManager().getLaunchIntentForPackage(ctx.getPackageName());
        PendingIntent tap = PendingIntent.getActivity(ctx, 0, open, PendingIntent.FLAG_IMMUTABLE);
        Notification n = new Notification.Builder(ctx, k.channel)
                .setSmallIcon(R.drawable.ic_notify)
                .setContentTitle("文法 SRS")
                .setContentText(p.getString("text", k.fallback))
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build();
        nm.notify(k.id, n);
        p.edit().clear().apply();
    }
}
