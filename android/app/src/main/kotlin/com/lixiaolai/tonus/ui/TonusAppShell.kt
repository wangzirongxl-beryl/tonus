package com.lixiaolai.tonus.ui

import android.Manifest
import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.MicOff
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteType
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberNavBackStack
import androidx.navigation3.ui.NavDisplay
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.syncEngine
import com.lixiaolai.tonus.data.toggleMic
import com.lixiaolai.tonus.ui.screens.ChordsBookEndPane
import com.lixiaolai.tonus.ui.screens.ChordsBookStartPane
import com.lixiaolai.tonus.ui.screens.ChordsScreen
import com.lixiaolai.tonus.ui.screens.MetronomeBookEndPane
import com.lixiaolai.tonus.ui.screens.MetronomeBookStartPane
import com.lixiaolai.tonus.ui.screens.MetronomeScreen
import com.lixiaolai.tonus.ui.screens.RhythmsBookEndPane
import com.lixiaolai.tonus.ui.screens.RhythmsBookStartPane
import com.lixiaolai.tonus.ui.screens.RhythmsScreen
import com.lixiaolai.tonus.ui.screens.SettingsBookEndPane
import com.lixiaolai.tonus.ui.screens.SettingsBookStartPane
import com.lixiaolai.tonus.ui.screens.SettingsScreen
import com.lixiaolai.tonus.ui.screens.TunerBookEndPane
import com.lixiaolai.tonus.ui.screens.TunerBookStartPane
import com.lixiaolai.tonus.ui.screens.TunerScreen
import com.lixiaolai.tonus.ui.theme.TonusTokens
import com.spina.tonus.generated.SpinaAdaptive
import com.spina.tonus.generated.SpinaNavPattern
import com.spina.tonus.generated.SpinaPosture
import kotlinx.serialization.Serializable

@Serializable data object TunerKey : NavKey
@Serializable data object MetronomeKey : NavKey
@Serializable data object ChordsKey : NavKey
@Serializable data object RhythmsKey : NavKey
@Serializable data object SettingsKey : NavKey

internal enum class BookPaneSlot { START, END }

internal fun resolveBookPaneSlots(isRtl: Boolean): Pair<BookPaneSlot, BookPaneSlot> =
    if (isRtl) BookPaneSlot.END to BookPaneSlot.START else BookPaneSlot.START to BookPaneSlot.END

internal fun resolveContentPaneCount(contentWidthDp: Float): Int = when {
    contentWidthDp >= 880f -> 3
    contentWidthDp >= 540f -> 2
    else -> 1
}

private enum class TonusNavTab(
    val key: NavKey,
    val routeId: String,
    val sectionKey: String,
    val fallbackLabel: String,
    val icon: ImageVector,
) {
    TUNER(TunerKey, "tuner", "tuner", "Tuner", Icons.Rounded.Tune),
    METRONOME(MetronomeKey, "metronome", "metronome", "Tempo", Icons.Rounded.Speed),
    CHORDS(ChordsKey, "chords", "chords", "Chords", Icons.Rounded.LibraryMusic),
    RHYTHMS(RhythmsKey, "rhythms", "rhythms", "Strums", Icons.Rounded.GraphicEq),
    SETTINGS(SettingsKey, "settings", "settings", "Settings", Icons.Rounded.Settings);

    companion object {
        fun fromRoute(route: String): TonusNavTab =
            entries.firstOrNull { it.routeId == route } ?: TUNER
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TonusAppShell(
    store: TonusStore,
    onRequestMicPermission: () -> Unit,
) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val ambientDirection = LocalLayoutDirection.current
    val initialTab = TonusNavTab.fromRoute(store.initialRoute)
    val backStack = rememberNavBackStack(initialTab.key)

    LaunchedEffect(store.initialRoute) {
        val target = TonusNavTab.fromRoute(store.initialRoute).key
        if (backStack.lastOrNull() != target) {
            backStack.clear()
            backStack.add(target)
        }
    }

    val currentKey = backStack.lastOrNull() ?: TunerKey
    val currentTab = TonusNavTab.entries.firstOrNull { it.key == currentKey } ?: TonusNavTab.TUNER
    val adaptiveInfo = currentWindowAdaptiveInfo(supportLargeAndXLargeWidth = true)
    val windowPosture = adaptiveInfo.windowPosture
    val occludingHinge = windowPosture.hingeList.firstOrNull { it.isOccluding || it.isSeparating }
    val isHalfOpenBook = occludingHinge != null &&
        !windowPosture.isTabletop &&
        !occludingHinge.isFlat &&
        occludingHinge.isVertical &&
        occludingHinge.isSeparating
    val spinaPosture = when {
        windowPosture.isTabletop -> SpinaPosture.TABLETOP
        isHalfOpenBook -> SpinaPosture.BOOK
        else -> SpinaPosture.FLAT
    }

    val handleToggleMic: () -> Unit = {
        val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        if (granted || store.micActive) store.toggleMic() else onRequestMicPermission()
    }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val spinaLayout = SpinaAdaptive.classify(
            widthDp = maxWidth.value.toDouble(),
            heightDp = maxHeight.value.toDouble(),
            posture = spinaPosture,
        )
        val navLayoutType = when (spinaLayout.navPattern) {
            SpinaNavPattern.PERMANENT_SIDEBAR_THREE_PANE -> NavigationSuiteType.NavigationDrawer
            SpinaNavPattern.NAVIGATION_RAIL_TWO_PANE,
            SpinaNavPattern.SPLIT_VIEW_TWO_PANE -> NavigationSuiteType.NavigationRail
            SpinaNavPattern.BOTTOM_BAR_SINGLE_PANE,
            SpinaNavPattern.TABLETOP_TOP_STAGE_BOTTOM_CONTROLS -> NavigationSuiteType.NavigationBar
        }
        val minGapDp = spinaLayout.gutterDp.dp

        NavigationSuiteScaffold(
            layoutType = navLayoutType,
            navigationSuiteItems = {
                TonusNavTab.entries.forEach { tab ->
                    item(
                        selected = currentTab == tab,
                        onClick = {
                            store.initialRoute = tab.routeId
                            backStack.clear()
                            backStack.add(tab.key)
                        },
                        icon = { Icon(tab.icon, contentDescription = null) },
                        label = {
                            Text(
                                text = store.t("nav", tab.sectionKey, tab.fallbackLabel),
                                maxLines = 1,
                                softWrap = false,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                    )
                }
            },
        ) {
            Scaffold(
                containerColor = MaterialTheme.colorScheme.background,
                topBar = {
                    TopAppBar(
                        title = {
                            Text(
                                text = store.t("nav", currentTab.sectionKey, currentTab.fallbackLabel),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                        actions = {
                            if (currentTab == TonusNavTab.TUNER || store.micActive) {
                                IconButton(onClick = handleToggleMic) {
                                    Icon(
                                        imageVector = if (store.micActive) Icons.Rounded.Mic else Icons.Rounded.MicOff,
                                        contentDescription = if (store.micActive) store.t("tuner", "micOn", "Live") else store.t("tuner", "micOff", "Listen"),
                                        tint = if (store.micActive) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        },
                        colors = TopAppBarDefaults.topAppBarColors(
                            containerColor = MaterialTheme.colorScheme.surfaceContainerLowest,
                        ),
                    )
                },
            ) { innerPadding ->
                var contentOrigin by remember { mutableStateOf(Offset.Zero) }
                val baseContent = @Composable { mod: Modifier ->
                    CompositionLocalProvider(LocalLayoutDirection provides ambientDirection) {
                        NavDisplay(
                            backStack = backStack,
                            onBack = { if (backStack.size > 1) backStack.removeLastOrNull() },
                            modifier = mod,
                            entryProvider = entryProvider {
                                entry<TunerKey> { TunerScreen(store = store, onToggleMic = handleToggleMic) }
                                entry<MetronomeKey> { MetronomeScreen(store = store) }
                                entry<ChordsKey> { ChordsScreen(store = store) }
                                entry<RhythmsKey> { RhythmsScreen(store = store) }
                                entry<SettingsKey> { SettingsScreen(store = store) }
                            },
                        )
                    }
                }

                BoxWithConstraints(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(innerPadding)
                        .consumeWindowInsets(innerPadding)
                        .imePadding()
                        .onGloballyPositioned { contentOrigin = it.positionInRoot() },
                ) {
                    val containerW = maxWidth
                    val containerH = maxHeight
                    val hinge = occludingHinge

                    if (hinge != null && !hinge.isVertical) {
                        // Horizontal occluding/separating hinge (both TABLETOP and flat dual-screen).
                        val relTopDp = with(density) { (hinge.bounds.top - contentOrigin.y).coerceAtLeast(0f).toDp() }
                        val relBotDp = with(density) { (hinge.bounds.bottom - contentOrigin.y).coerceAtLeast(0f).toDp() }
                        val gapDp = (relBotDp - relTopDp).coerceAtLeast(minGapDp)
                        val topPaneH = relTopDp.coerceIn(0.dp, containerH)
                        val bottomPaneH = (containerH - topPaneH - gapDp).coerceAtLeast(0.dp)
                        if (spinaLayout.navPattern == SpinaNavPattern.TABLETOP_TOP_STAGE_BOTTOM_CONTROLS && currentTab == TonusNavTab.TUNER) {
                            Column(modifier = Modifier.fillMaxSize()) {
                                Box(modifier = Modifier.fillMaxWidth().height(topPaneH)) {
                                    baseContent(Modifier.fillMaxSize())
                                }
                                Spacer(modifier = Modifier.height(gapDp))
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(bottomPaneH)
                                        .padding(horizontal = TonusTokens.spaceLG),
                                    horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Button(onClick = handleToggleMic, modifier = Modifier.weight(1f).heightIn(min = TonusTokens.touchMin)) {
                                        Text(
                                            text = if (store.micActive) store.t("tuner", "micOn", "Live") else store.t("tuner", "micOff", "Listen"),
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    OutlinedButton(
                                        onClick = { store.autoMode = !store.autoMode; store.syncEngine() },
                                        modifier = Modifier.weight(1f).heightIn(min = TonusTokens.touchMin),
                                    ) {
                                        Text(
                                            text = if (store.autoMode) store.t("tuner", "autoMode", "Auto") else store.t("tuner", "manualMode", "Manual"),
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        } else {
                            // Keep non-tuner tabs and flat horizontal-hinge devices cleanly in the larger unobstructed pane.
                            val useTop = topPaneH >= bottomPaneH
                            Box(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .padding(
                                        top = if (useTop) 0.dp else (topPaneH + gapDp).coerceAtMost(containerH),
                                        bottom = if (useTop) (containerH - topPaneH).coerceAtLeast(0.dp) else 0.dp,
                                    ),
                            ) {
                                baseContent(Modifier.fillMaxSize())
                            }
                        }
                    } else if (hinge != null && hinge.isVertical) {
                        // Force LTR for physical hinge coordinate math so RTL layouts never place content behind the crease.
                        val relLeftDp = with(density) { (hinge.bounds.left - contentOrigin.x).coerceAtLeast(0f).toDp() }
                        val relRightDp = with(density) { (hinge.bounds.right - contentOrigin.x).coerceAtLeast(0f).toDp() }
                        val gapDp = (relRightDp - relLeftDp).coerceAtLeast(minGapDp)
                        val leftPaneW = relLeftDp.coerceIn(0.dp, containerW)
                        val rightPaneW = (containerW - leftPaneW - gapDp).coerceAtLeast(0.dp)
                        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                            val showBookDual = isHalfOpenBook && leftPaneW >= 240.dp && rightPaneW >= 240.dp
                            if (showBookDual) {
                                // Preserve physical hinge coordinates while mirroring logical start/end roles in RTL.
                                val (leftSlot, rightSlot) = resolveBookPaneSlots(ambientDirection == LayoutDirection.Rtl)
                                val renderSlot: @Composable (BookPaneSlot) -> Unit = { slot ->
                                    when (currentTab) {
                                        TonusNavTab.TUNER -> if (slot == BookPaneSlot.START) TunerBookStartPane(store = store, onToggleMic = handleToggleMic) else TunerBookEndPane(store = store)
                                        TonusNavTab.METRONOME -> if (slot == BookPaneSlot.START) MetronomeBookStartPane(store = store) else MetronomeBookEndPane(store = store)
                                        TonusNavTab.CHORDS -> if (slot == BookPaneSlot.START) ChordsBookStartPane(store = store) else ChordsBookEndPane(store = store)
                                        TonusNavTab.RHYTHMS -> if (slot == BookPaneSlot.START) RhythmsBookStartPane(store = store) else RhythmsBookEndPane(store = store)
                                        TonusNavTab.SETTINGS -> if (slot == BookPaneSlot.START) SettingsBookStartPane(store = store) else SettingsBookEndPane(store = store)
                                    }
                                }
                                Row(modifier = Modifier.fillMaxSize()) {
                                    Box(modifier = Modifier.width(leftPaneW).fillMaxHeight()) {
                                        CompositionLocalProvider(LocalLayoutDirection provides ambientDirection) {
                                            renderSlot(leftSlot)
                                        }
                                    }
                                    Spacer(modifier = Modifier.width(gapDp))
                                    Box(modifier = Modifier.width(rightPaneW).fillMaxHeight()) {
                                        CompositionLocalProvider(LocalLayoutDirection provides ambientDirection) {
                                            renderSlot(rightSlot)
                                        }
                                    }
                                }
                            } else {
                                val useLeft = leftPaneW >= rightPaneW
                                Box(
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .padding(
                                            start = if (useLeft) 0.dp else (leftPaneW + gapDp).coerceAtMost(containerW),
                                            end = if (useLeft) (containerW - leftPaneW).coerceAtLeast(0.dp) else 0.dp,
                                        ),
                                ) {
                                    baseContent(Modifier.fillMaxSize())
                                }
                            }
                        }
                    } else {
                        baseContent(Modifier.fillMaxSize())
                    }
                }
            }
        }
    }
}
