# ProGuard rules for Haven

# Keep all Activities, Services, and BroadcastReceivers
-keep public class * extends android.app.Activity
-keep public class * extends android.app.Service
-keep public class * extends android.content.BroadcastReceiver

# Keep all views
-keep public class * extends android.view.View {
    public <init>(android.content.Context);
    public <init>(android.content.Context, android.util.AttributeSet);
    public <init>(android.content.Context, android.util.AttributeSet, int);
}

# Keep all Parcelable classes
-keep class * implements android.os.Parcelable {
    public static final android.os.Parcelable$Creator *;
}

# Keep native methods
-keep class * extends java.lang.Object {
    native <methods>;
}

# Keep R class
-keep class **.R$* {
    *;
}

# Keep JSON classes
-keep class org.json.** {
    *;
}

# Keep classes in be.kjellknapen.haven package
-keep class be.kjellknapen.haven.** {
    *;
}

# Don't obfuscate native library names
-keep class * {
    native <methods>;
}

# Allow warnings for unused code
-allowaccessmodification
-keepattributes Signature
-keepattributes *Annotation*

# Optimization passes
-optimizations !code/simplification/arithmetic
-optimizationpasses 5
-allowaccessmodification

# Android specific
-keep class * implements android.os.Parcelable {
    public static final android.os.Parcelable$Creator *;
}

# For better performance with reflection
-keepclassmembers class * {
    @android.webkit.JavascriptInterface <methods>;
}
