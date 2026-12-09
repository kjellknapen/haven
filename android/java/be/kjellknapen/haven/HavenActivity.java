package be.kjellknapen.haven;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.RectF;
import android.graphics.Region;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.StateListDrawable;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.media.MediaPlayer;
import android.os.Bundle;
import android.os.Handler;
import android.util.Log;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.FrameLayout;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

public final class HavenActivity extends Activity {
    private final Handler handler = new Handler();
    private FrameLayout root;
    private FrameLayout buttons;
    private RuneView canvas;
    private SurfaceView video;
    private SurfaceHolder holder;
    private MediaPlayer player;
    private Process nativeProcess;
    private DataOutputStream commands;
    private String location;
    private String buttonLayout;
    private RectF videoRectangle;
    private boolean fillVideo;
    private RectF[] overlays = new RectF[0];
    private int videoWidth = 640;
    private int videoHeight = 360;
    private volatile boolean resumed;
    private boolean surfaceReady;
    private volatile boolean destroyed;
    private volatile boolean audible;
    private volatile AudioTrack audio;
    private int audioRate;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
            | WindowManager.LayoutParams.FLAG_FULLSCREEN | WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED
            | WindowManager.LayoutParams.FLAG_DISMISS_KEYGUARD);
        root = new FrameLayout(this) {
            @Override public boolean onInterceptTouchEvent(MotionEvent event) { return false; }
            @Override public boolean onTouchEvent(MotionEvent event) {
                if (event.getAction() == MotionEvent.ACTION_DOWN) pointer(2, event.getX(), event.getY());
                else if (event.getAction() == MotionEvent.ACTION_UP || event.getAction() == MotionEvent.ACTION_CANCEL) pointer(3, event.getX(), event.getY());
                dimSystemBars();
                return true;
            }
            @Override protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
                super.onSizeChanged(width, height, oldWidth, oldHeight);
                viewport(width, height);
            }
        };
        canvas = new RuneView();
        video = new SurfaceView(this);
        holder = video.getHolder();
        holder.setType(SurfaceHolder.SURFACE_TYPE_PUSH_BUFFERS);
        holder.addCallback(new SurfaceHolder.Callback() {
            public void surfaceCreated(SurfaceHolder value) { surfaceReady = true; startPlayer(); }
            public void surfaceChanged(SurfaceHolder value, int format, int width, int height) {}
            public void surfaceDestroyed(SurfaceHolder value) { surfaceReady = false; stopPlayer(); }
        });
        root.addView(video, new FrameLayout.LayoutParams(1,1));
        root.addView(canvas, new FrameLayout.LayoutParams(-1, -1));
        buttons = new FrameLayout(this);
        root.addView(buttons, new FrameLayout.LayoutParams(-1,-1));
        setContentView(root);
        dimSystemBars();
        new Thread(new Runnable() { public void run() { startNative(); } }, "Haven Rust host").start();
    }

    private void dimSystemBars() {
        root.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LOW_PROFILE);
    }

    @Override protected void onResume() { super.onResume(); resumed = true; send(7,new byte[0]); startPlayer(); }
    @Override protected void onPause() { resumed = false; audible = false; stopPlayer(); super.onPause(); }
    @Override protected void onNewIntent(Intent intent) { super.onNewIntent(intent); send(7,new byte[0]); }
    @Override public void onBackPressed() { send(4,new byte[0]); }
    @Override public void onWindowFocusChanged(boolean focused) { super.onWindowFocusChanged(focused); if (focused && root != null) dimSystemBars(); }

    @Override protected void onDestroy() {
        destroyed = true;
        handler.removeCallbacksAndMessages(null);
        stopPlayer();
        synchronized (this) {
            try { if (commands != null) commands.close(); } catch (IOException ignored) {}
            if (nativeProcess != null) nativeProcess.destroy();
        }
        super.onDestroy();
    }

    private File executable(String name) throws IOException {
        File path = new File(getFilesDir(), name);
        File apk = new File(getApplicationInfo().sourceDir);
        String version = apk.getPath() + ":" + apk.lastModified() + ":" + apk.length();
        if (path.isFile() && path.canExecute() && version.equals(getPreferences(MODE_PRIVATE).getString(name, ""))) return path;
        File temporary = new File(getFilesDir(), name + ".new");
        InputStream source = getAssets().open(name);
        try {
            FileOutputStream destination = new FileOutputStream(temporary);
            try {
                byte[] buffer = new byte[65536];
                int count;
                while ((count = source.read(buffer)) != -1) destination.write(buffer,0,count);
                destination.getFD().sync();
            } finally { destination.close(); }
        } finally { source.close(); }
        temporary.setReadable(false,false);
        temporary.setWritable(false,false);
        if (!temporary.setReadable(true,true) || !temporary.setWritable(true,true) || !temporary.setExecutable(true,true)
            || !temporary.renameTo(path)) throw new IOException("Cannot prepare native executable");
        if (!getPreferences(MODE_PRIVATE).edit().putString(name, version).commit()) throw new IOException("Cannot record native executable version");
        return path;
    }

    private void startNative() {
        AudioTrack currentAudio = null;
        try {
            executable("haven-camera-audio");
            File app = executable("haven-tablet");
            final Process process = new ProcessBuilder(app.getAbsolutePath()).directory(getFilesDir()).start();
            synchronized (this) {
                if (destroyed) { process.destroy(); return; }
                nativeProcess = process;
                commands = new DataOutputStream(process.getOutputStream());
            }
            handler.post(new Runnable() { public void run() { viewport(root.getWidth(),root.getHeight()); } });
            DataInputStream input = new DataInputStream(process.getInputStream());
            while (!destroyed) {
                int kind = input.readUnsignedByte();
                int length = input.readInt();
                if (length < 0 || length > 8400000) throw new IOException("Invalid native message length");
                byte[] data = new byte[length];
                input.readFully(data);
                if (kind == 1) frame(data);
                else if (kind == 2) {
                    if (length < 6 || (length-6)%2 != 0) throw new IOException("Invalid audio frame");
                    int rate = integer(data,0);
                    int channels = (data[4]&255)*256+(data[5]&255);
                    if (rate < 8000 || rate > 48000 || channels != 1) throw new IOException("Invalid audio format");
                    if (audible && resumed) {
                        if (audio == null || audioRate != rate) {
                            if (audio != null) { audio.stop(); audio.release(); }
                            int size = Math.max(AudioTrack.getMinBufferSize(rate,AudioFormat.CHANNEL_OUT_MONO,AudioFormat.ENCODING_PCM_16BIT),rate/2);
                            audio = new AudioTrack(AudioManager.STREAM_MUSIC,rate,AudioFormat.CHANNEL_OUT_MONO,AudioFormat.ENCODING_PCM_16BIT,size,AudioTrack.MODE_STREAM);
                            currentAudio = audio;
                            audioRate = rate;
                            audio.play();
                            Log.i("Haven","Native camera audio playback started");
                        }
                        int offset = 6;
                        while (offset < data.length) {
                            int wrote = audio.write(data,offset,data.length-offset);
                            if (wrote <= 0) throw new IOException("Audio playback stopped");
                            offset += wrote;
                        }
                    }
                } else if (kind == 3 && length == 1) {
                    audible = data[0] == 1;
                    if (!audible && audio != null) { audio.pause(); audio.flush(); audio.play(); }
                } else if (kind == 4 && length < 160) {
                    final String address = new String(data,"UTF-8");
                    if (!address.startsWith("rtsp://127.0.0.1:")) throw new IOException("Invalid private video address");
                    handler.post(new Runnable() { public void run() { location = address; startPlayer(); } });
                } else throw new IOException("Invalid native message");
            }
        } catch (Exception failure) {
            if (!destroyed) Log.e("Haven","Native host stopped: " + failure.getClass().getSimpleName());
        } finally {
            if (currentAudio != null) { currentAudio.stop(); currentAudio.release(); }
            audio = null;
            synchronized (this) {
                try { if (commands != null) commands.close(); } catch (IOException ignored) {}
                commands = null;
                if (nativeProcess != null) nativeProcess.destroy();
                nativeProcess = null;
            }
            if (!destroyed) handler.postDelayed(new Runnable() { public void run() {
                stopPlayer();
                new Thread(new Runnable() { public void run() { startNative(); } },"Haven recovery").start();
            } },3000);
        }
    }

    private static int integer(byte[] data, int offset) {
        return (data[offset]&255)<<24 | (data[offset+1]&255)<<16 | (data[offset+2]&255)<<8 | data[offset+3]&255;
    }

    private synchronized void send(int kind, byte[] data) {
        if (commands == null || destroyed) return;
        try { commands.writeByte(kind); commands.writeInt(data.length); commands.write(data); commands.flush(); }
        catch (IOException failure) { if (nativeProcess != null) nativeProcess.destroy(); }
    }

    private void viewport(int width, int height) {
        height = viewportHeight(height,getWindowManager().getDefaultDisplay().getHeight(),
            getPackageManager().getApplicationEnabledSetting("com.android.systemui") == PackageManager.COMPONENT_ENABLED_STATE_DISABLED);
        if (width < 320 || height < 240) return;
        byte[] data = new byte[8];
        put(data,0,width); put(data,4,height); send(1,data);
    }
    static int viewportHeight(int windowHeight, int usableHeight, boolean systemUiDisabled) {
        return systemUiDisabled ? windowHeight : Math.min(windowHeight,usableHeight);
    }
    private static void put(byte[] data, int offset, int value) {
        for (int i=0;i<4;i++) data[offset+i] = (byte)(value >>> (24-8*i));
    }
    private void pointer(int kind, float x, float y) {
        byte[] data = new byte[8];
        put(data,0,Float.floatToIntBits(x)); put(data,4,Float.floatToIntBits(y)); send(kind,data);
    }

    private void frame(byte[] data) throws Exception {
        if (data.length < 4) throw new IOException("Invalid Rune frame");
        int metaLength = integer(data,0);
        if (metaLength < 0 || metaLength > 65536 || metaLength+4 > data.length) throw new IOException("Invalid Rune metadata");
        final JSONObject metadata = new JSONObject(new String(data,4,metaLength,"UTF-8"));
        int width = metadata.getInt("width"), height = metadata.getInt("height");
        if (width < 320 || width > 1920 || height < 240 || height > 1920 || width*height > 2073600 || data.length-metaLength-4 != width*height*4) throw new IOException("Invalid Rune bitmap size");
        final Bitmap bitmap = decodeBitmap(data,metaLength+4,width,height);
        handler.post(new Runnable() { public void run() {
            if (destroyed) { bitmap.recycle(); return; }
            canvas.replace(bitmap);
            try {
                JSONArray rectangle = metadata.optJSONArray("video");
                videoRectangle = rectangle == null ? null : rectangle(rectangle);
                fillVideo = metadata.getBoolean("fill");
                JSONArray regions = metadata.getJSONArray("overlays");
                overlays = new RectF[regions.length()];
                for (int i=0;i<overlays.length;i++) overlays[i] = rectangle(regions.getJSONArray(i));
                layoutVideo();
                JSONArray controls = metadata.getJSONArray("buttons");
                String layout = controls.toString();
                if (!layout.equals(buttonLayout)) {
                  buttons.removeAllViews();
                  for (int i=0;i<controls.length();i++) {
                    JSONObject control = controls.getJSONObject(i);
                    JSONArray rect = control.getJSONArray("rect");
                    final float x = (float)(rect.getDouble(0)+rect.getDouble(2)/2);
                    final float y = (float)(rect.getDouble(1)+rect.getDouble(3)/2);
                    Button button = new Button(HavenActivity.this);
                    button.setContentDescription(control.getString("label"));
                    StateListDrawable background = new StateListDrawable();
                    background.addState(new int[]{android.R.attr.state_focused},new ColorDrawable(0x55ff5880));
                    background.addState(new int[]{},new ColorDrawable(0x00000000));
                    button.setBackgroundDrawable(background);
                    button.setOnClickListener(new View.OnClickListener() { public void onClick(View view) { pointer(8,x,y); } });
                    FrameLayout.LayoutParams bounds = new FrameLayout.LayoutParams((int)rect.getDouble(2),(int)rect.getDouble(3));
                    bounds.leftMargin = (int)rect.getDouble(0); bounds.topMargin = (int)rect.getDouble(1);
                    buttons.addView(button,bounds);
                  }
                  buttonLayout = layout;
                }
                startPlayer();
            } catch (Exception failure) { Log.e("Haven","Invalid layout metadata"); }
        } });
    }

    static Bitmap decodeBitmap(byte[] data, int offset, int width, int height) {
        int[] pixels = new int[width*height];
        ByteBuffer.wrap(data,offset,pixels.length*4).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer().get(pixels);
        return Bitmap.createBitmap(pixels,width,height,Bitmap.Config.ARGB_8888);
    }

    private static RectF rectangle(JSONArray values) throws Exception {
        float x = (float)values.getDouble(0), y = (float)values.getDouble(1);
        return new RectF(x,y,x+(float)values.getDouble(2),y+(float)values.getDouble(3));
    }

    private void layoutVideo() {
        FrameLayout.LayoutParams bounds = new FrameLayout.LayoutParams(1,1);
        if (videoRectangle != null) {
            float scale = fillVideo ? Math.max(videoRectangle.width()/videoWidth,videoRectangle.height()/videoHeight)
                : Math.min(videoRectangle.width()/videoWidth,videoRectangle.height()/videoHeight);
            bounds.width = Math.max(1,(int)Math.ceil(videoWidth*scale));
            bounds.height = Math.max(1,(int)Math.ceil(videoHeight*scale));
            bounds.leftMargin = (int)(videoRectangle.centerX()-bounds.width/2f);
            bounds.topMargin = (int)(videoRectangle.centerY()-bounds.height/2f);
        }
        video.setLayoutParams(bounds);
    }

    private void startPlayer() {
        if (player != null || destroyed || !resumed || !surfaceReady || location == null) return;
        final MediaPlayer next = new MediaPlayer();
        player = next;
        next.setDisplay(holder);
        next.setOnVideoSizeChangedListener(new MediaPlayer.OnVideoSizeChangedListener() { public void onVideoSizeChanged(MediaPlayer current, int width, int height) {
            if (player == current && width > 0 && height > 0) { videoWidth = width; videoHeight = height; layoutVideo(); }
        } });
        next.setOnPreparedListener(new MediaPlayer.OnPreparedListener() { public void onPrepared(MediaPlayer prepared) {
            if (player != prepared) return;
            prepared.start(); send(5,new byte[0]); Log.i("Haven","Native video decoder started");
        } });
        next.setOnErrorListener(new MediaPlayer.OnErrorListener() { public boolean onError(MediaPlayer failed, int what, int extra) {
            if (player == failed) {
                Log.e("Haven","Native video error " + what + "/" + extra);
                stopPlayer(); send(6,new byte[0]);
                handler.postDelayed(new Runnable() { public void run() { startPlayer(); } },3000);
            }
            return true;
        } });
        try { next.setDataSource(location); next.prepareAsync(); }
        catch (Exception failure) { stopPlayer(); send(6,new byte[0]); handler.postDelayed(new Runnable() { public void run() { startPlayer(); } },3000); }
    }

    private void stopPlayer() {
        if (player != null) { player.release(); player = null; }
    }

    static void drawFrame(Canvas target, Bitmap frame, RectF videoRectangle, RectF[] overlays) {
        if (frame == null) return;
        if (videoRectangle == null) { target.drawBitmap(frame,0,0,null); return; }
        target.save();
        target.clipRect(videoRectangle,Region.Op.DIFFERENCE);
        target.drawBitmap(frame,0,0,null);
        target.restore();
        for (RectF overlay : overlays) {
            target.save();
            target.clipRect(videoRectangle);
            target.clipRect(overlay);
            target.drawBitmap(frame,0,0,null);
            target.restore();
        }
    }

    private final class RuneView extends View {
        private Bitmap bitmap;
        RuneView() { super(HavenActivity.this); }
        void replace(Bitmap replacement) { Bitmap previous = bitmap; bitmap = replacement; invalidate(); if (previous != null) previous.recycle(); }
        @Override protected void onDraw(Canvas target) { drawFrame(target,bitmap,videoRectangle,overlays); }
    }
}
