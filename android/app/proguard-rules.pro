# Keep all JNI native entry points and their exact method descriptors.
-keepclasseswithmembernames,includedescriptorclasses class * {
    native <methods>;
}

# Preserve Spina C-ABI bridge and Tonus native/core bridge classes.
-keep class com.lixiaolai.tonus.core.** { *; }
-keep class com.lixiaolai.tonus.audio.** { *; }
-keep class com.lixiaolai.tonus.generated.** { *; }

# Keep Kotlinx Serialization generated serializers, companions, and nav keys.
-keepattributes *Annotation*, InnerClasses, Signature
-dontnote kotlinx.serialization.AnnotationsKt

-keep,includedescriptorclasses class com.lixiaolai.tonus.**$$serializer { *; }
-keepclassmembers class com.lixiaolai.tonus.** {
    *** Companion;
}
-keepclasseswithmembers class com.lixiaolai.tonus.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep @kotlinx.serialization.Serializable class com.lixiaolai.tonus.** { *; }
