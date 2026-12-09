package be.kjellknapen.haven;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.RectF;

public final class HavenHostChecks {
    public static void main(String[] arguments) {
        if (HavenActivity.viewportHeight(480,444,false) != 444 || HavenActivity.viewportHeight(480,444,true) != 480
                || HavenActivity.viewportHeight(300,444,false) != 300) {
            throw new AssertionError("Viewport must fit normal Android or fill the dedicated display");
        }
        byte[] frame = {99, 99, 99, 0x21, 0x43, 0x65, (byte)255, 0x76, 0x54, 0x32, (byte)255};
        Bitmap first = HavenActivity.decodeBitmap(frame, 3, 2, 1);
        if (first.getPixel(0, 0) != 0xff654321 || first.getPixel(1, 0) != 0xff325476) {
            throw new AssertionError("BGRA decoding must preserve colors and metadata offset");
        }
        frame[5] = 0;
        Bitmap second = HavenActivity.decodeBitmap(frame, 3, 2, 1);
        if (first.isRecycled() || first.getPixel(0, 0) != 0xff654321 || second.getPixel(0, 0) != 0xff004321) {
            throw new AssertionError("Frames must own independent pixel storage");
        }
        first.recycle();
        second.recycle();
        Bitmap frameImage = Bitmap.createBitmap(32,32,Bitmap.Config.ARGB_8888);
        frameImage.eraseColor(0xff112233);
        Bitmap display = Bitmap.createBitmap(32,32,Bitmap.Config.ARGB_8888);
        display.eraseColor(0xffabcdef);
        HavenActivity.drawFrame(new Canvas(display),frameImage,new RectF(4,4,28,28),new RectF[]{new RectF(8,8,16,16)});
        if (display.getPixel(0,0) != 0xff112233 || display.getPixel(20,20) != 0xffabcdef || display.getPixel(10,10) != 0xff112233) {
            throw new AssertionError("Video must fill the cutout while Rune overlays remain visible");
        }
        frameImage.recycle();
        display.recycle();
        System.out.println("Haven bitmap checks passed");
    }
}
