# The page calls these by name.
-keepclassmembers class io.github.retr0devjpg.mkii.MainActivity$Screen {
    @android.webkit.JavascriptInterface <methods>;
}
# Rust calls this by name.
-keepclassmembers class io.github.retr0devjpg.mkii.MainActivity {
    public boolean installUpdate(java.lang.String);
}
