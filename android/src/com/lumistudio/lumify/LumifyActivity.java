package com.lumistudio.lumify;

import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;
import android.view.WindowManager;

public class LumifyActivity extends NativeActivity {
    static {
        System.loadLibrary("lumify_android");
    }

    private MediaSession mediaSession;

    public static native void nativeOnDeepLink(String url);
    public static native void nativeOnMediaCommand(int code);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        int swDp = getResources().getConfiguration().smallestScreenWidthDp;
        setRequestedOrientation(
                swDp >= 520
                        ? ActivityInfo.SCREEN_ORIENTATION_SENSOR
                        : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        );
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        setupMediaSession();
        dispatchIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        dispatchIntent(intent);
    }

    @Override
    protected void onDestroy() {
        if (mediaSession != null) {
            mediaSession.setActive(false);
            mediaSession.release();
            mediaSession = null;
        }
        super.onDestroy();
    }

    private void dispatchIntent(Intent intent) {
        if (intent == null) {
            return;
        }
        Uri data = intent.getData();
        if (data != null && "lumify".equalsIgnoreCase(data.getScheme())) {
            nativeOnDeepLink(data.toString());
        }
    }

    private void setupMediaSession() {
        try {
            mediaSession = new MediaSession(this, "LumifyMediaSession");
            mediaSession.setCallback(new MediaSession.Callback() {
                @Override
                public void onPlay() {
                    nativeOnMediaCommand(1);
                }

                @Override
                public void onPause() {
                    nativeOnMediaCommand(2);
                }

                @Override
                public void onSkipToNext() {
                    nativeOnMediaCommand(4);
                }

                @Override
                public void onSkipToPrevious() {
                    nativeOnMediaCommand(5);
                }
            });
            mediaSession.setActive(true);
        } catch (Throwable ignored) {
        }
    }

    public void updateMediaSession(final String title, final String artist, final boolean isPlaying) {
        runOnUiThread(() -> {
            if (mediaSession == null) {
                return;
            }
            try {
                MediaMetadata meta = new MediaMetadata.Builder()
                        .putString(MediaMetadata.METADATA_KEY_TITLE, title != null ? title : "Lumify")
                        .putString(MediaMetadata.METADATA_KEY_ARTIST, artist != null ? artist : "")
                        .build();
                mediaSession.setMetadata(meta);

                long actions = PlaybackState.ACTION_PLAY
                        | PlaybackState.ACTION_PAUSE
                        | PlaybackState.ACTION_PLAY_PAUSE
                        | PlaybackState.ACTION_SKIP_TO_NEXT
                        | PlaybackState.ACTION_SKIP_TO_PREVIOUS;
                PlaybackState state = new PlaybackState.Builder()
                        .setActions(actions)
                        .setState(
                                isPlaying ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                                PlaybackState.PLAYBACK_POSITION_UNKNOWN,
                                1.0f
                        )
                        .build();
                mediaSession.setPlaybackState(state);
            } catch (Throwable ignored) {
            }
        });
    }

    /**
     * Dynamically unlocks landscape rotation ONLY on Fullscreen Lyrics (or always on tablets).
     */
    public void setAllowLandscape(final boolean allow) {
        runOnUiThread(() -> {
            setRequestedOrientation(
                    allow
                            ? ActivityInfo.SCREEN_ORIENTATION_SENSOR
                            : ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            );
        });
    }

    /**
     * Opens Google / Discord OAuth PKCE in the system browser; returns to lumify://auth/callback.
     */
    public void openUrlInBrowser(final String url) {
        runOnUiThread(() -> {
            if (url == null || url.isEmpty()) {
                return;
            }
            try {
                Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                i.addCategory(Intent.CATEGORY_BROWSABLE);
                startActivity(i);
            } catch (Throwable firstErr) {
                Log.w("Lumify", "Direct browser launch failed, trying NEW_TASK chooser", firstErr);
                try {
                    Intent fallback = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                    fallback.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    startActivity(Intent.createChooser(fallback, "Lumify Sign-In"));
                } catch (Throwable secondErr) {
                    Log.e("Lumify", "Failed to open browser URL: " + url, secondErr);
                }
            }
        });
    }
}
