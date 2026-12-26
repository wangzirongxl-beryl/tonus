package com.lixiaolai.tonus.ui.theme

import android.os.Build
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Typography
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext
import com.lixiaolai.tonus.core.TonusThemeId

val LocalTonusExtraColors = staticCompositionLocalOf { extraColorsFor(TonusThemeId.EMERALD) }

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TonusTheme(
    themeId: TonusThemeId,
    dynamicColor: Boolean,
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val useDynamic = dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val colorScheme = if (useDynamic) {
        if (themeId.prefersDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    } else {
        staticColorSchemeFor(themeId)
    }
    val staticExtra = extraColorsFor(themeId)
    val extra = if (useDynamic) {
        staticExtra.copy(
            accentBright = colorScheme.primary,
            onAccentBright = colorScheme.onPrimary,
            dialTunedText = if (themeId.prefersDark) colorScheme.primary else staticExtra.dialTunedText,
            swatch = colorScheme.primary,
        )
    } else {
        staticExtra
    }

    CompositionLocalProvider(LocalTonusExtraColors provides extra) {
        MaterialExpressiveTheme(
            colorScheme = colorScheme,
            motionScheme = MotionScheme.expressive(),
            typography = Typography(),
            content = content,
        )
    }
}
