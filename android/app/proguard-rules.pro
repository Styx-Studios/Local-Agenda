# The Rust core (crates/ffi) is loaded through JNA: JNA finds native methods and callback structs by
# reflection, and the UniFFI bindings (com.localagenda.app.ffi) declare the native functions by name.
# Without these rules R8 renames or removes what JNA looks for and the app crashes on first use.
-keep class com.sun.jna.** { *; }
-keep class net.java.dev.jna.** { *; }
-keep class com.localagenda.app.ffi.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }

# java.awt/javax.swing do not exist on Android (only stubs in android.jar); JNA loads Native$AWT
# with residual references that R8 complains about in release.
-dontwarn com.sun.jna.Native$AWT
-dontwarn java.awt.**
-dontwarn javax.swing.**
-dontwarn java.beans.Beans
