# JNA finds the bindings' classes and fields by name.
-keep class com.sun.jna.** { *; }
-keep class * extends com.sun.jna.** { *; }
-keep class formula.core.bindings.** { *; }
-dontwarn java.awt.**
