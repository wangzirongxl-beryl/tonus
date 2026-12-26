package com.lixiaolai.tonus.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.Button
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.lixiaolai.tonus.core.RhythmPatternModel
import com.lixiaolai.tonus.core.TonusRhythmSequencer
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.toggleRhythmPlayback
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.LocalTonusExtraColors
import com.lixiaolai.tonus.ui.theme.TonusTokens

private fun rhythmCategories(store: TonusStore): List<Pair<String, String>> = listOf(
    "all" to store.t("rhythms", "all", "All"),
    "strum" to store.t("rhythms", "strum", "Strum"),
    "pick" to store.t("rhythms", "pick", "Pick"),
    "groove" to store.t("rhythms", "groove", "Groove"),
)

@Composable
fun RhythmsScreen(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val filtered = if (store.rhythmCategory == "all") store.rhythms else store.rhythms.filter { it.category == store.rhythmCategory }
    val selected = filtered.firstOrNull { it.id == store.selectedRhythmId } ?: filtered.firstOrNull()

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val paneCount = resolveContentPaneCount(maxWidth.value)
        val isWideTriple = paneCount >= 3
        val isTwoPane = paneCount >= 2

        if (isWideTriple) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(TonusTokens.spaceXL),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
            ) {
                RhythmCategoryRail(
                    store = store,
                    modifier = Modifier.width(TonusTokens.categoryRailWidth).fillMaxHeight(),
                )
                RhythmPatternListPane(
                    store = store,
                    filtered = filtered,
                    showCategoryRow = false,
                    modifier = Modifier.weight(1.0f).fillMaxHeight(),
                )
                RhythmStagePane(
                    store = store,
                    pattern = selected,
                    modifier = Modifier.weight(1.25f).fillMaxHeight(),
                )
            }
        } else if (isTwoPane) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(TonusTokens.spaceLG),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
            ) {
                RhythmPatternListPane(
                    store = store,
                    filtered = filtered,
                    showCategoryRow = true,
                    modifier = Modifier.weight(0.95f).fillMaxHeight(),
                )
                RhythmStagePane(
                    store = store,
                    pattern = selected,
                    modifier = Modifier.weight(1.05f).fillMaxHeight(),
                )
            }
        } else {
            val listState = rememberLazyListState()
            val cats = rhythmCategories(store)
            LaunchedEffect(store.rhythmPlaying, store.playingRhythmId) {
                if (store.rhythmPlaying) {
                    val targetId = store.playingRhythmId ?: return@LaunchedEffect
                    val idx = filtered.indexOfFirst { it.id == targetId }
                    if (idx >= 0) {
                        listState.scrollToItem(idx + 1)
                    }
                }
            }
            LazyColumn(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(TonusTokens.spaceLG),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
            ) {
                item(key = "categories") {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM)) {
                        items(cats, key = { it.first }) { (key, label) ->
                            FilterChip(
                                selected = store.rhythmCategory == key,
                                onClick = { store.rhythmCategory = key },
                                label = { Text(label, maxLines = 1, softWrap = false) },
                            )
                        }
                    }
                }
                items(filtered, key = { it.id }) { pattern ->
                    RhythmCard(store = store, pattern = pattern)
                }
            }
        }
    }
}

@Composable
fun RhythmsBookStartPane(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val filtered = if (store.rhythmCategory == "all") store.rhythms else store.rhythms.filter { it.category == store.rhythmCategory }
    RhythmPatternListPane(
        store = store,
        filtered = filtered,
        showCategoryRow = true,
        modifier = modifier.fillMaxSize().padding(TonusTokens.spaceMD),
    )
}

@Composable
fun RhythmsBookEndPane(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val filtered = if (store.rhythmCategory == "all") store.rhythms else store.rhythms.filter { it.category == store.rhythmCategory }
    val selected = filtered.firstOrNull { it.id == store.selectedRhythmId } ?: filtered.firstOrNull()
    RhythmStagePane(
        store = store,
        pattern = selected,
        modifier = modifier.fillMaxSize().padding(TonusTokens.spaceMD),
    )
}

@Composable
private fun RhythmCategoryRail(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val extra = LocalTonusExtraColors.current
    val cats = rhythmCategories(store)
    OutlinedCard(
        modifier = modifier,
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            Text(
                text = store.t("nav", "rhythms", "Practice"),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(horizontal = TonusTokens.spaceLG, vertical = TonusTokens.spaceMD),
            )
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = TonusTokens.spaceSM, vertical = TonusTokens.spaceXS),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
            ) {
                items(cats, key = { it.first }) { (key, label) ->
                    val selected = store.rhythmCategory == key
                    Surface(
                        shape = RoundedCornerShape(TonusTokens.radiusSM),
                        color = if (selected) cs.secondaryContainer else cs.surfaceContainerLow,
                        border = if (selected) BorderStroke(TonusTokens.cardBorder, extra.accentBright) else null,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = TonusTokens.touchMin)
                            .clickable(role = Role.Button) { store.rhythmCategory = key },
                    ) {
                        Box(
                            modifier = Modifier.padding(horizontal = TonusTokens.spaceMD),
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                color = if (selected) cs.onSecondaryContainer else cs.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun RhythmPatternListPane(
    store: TonusStore,
    filtered: List<RhythmPatternModel>,
    showCategoryRow: Boolean,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val extra = LocalTonusExtraColors.current
    val cats = rhythmCategories(store)
    val listState = rememberLazyListState()

    LaunchedEffect(store.rhythmPlaying, store.playingRhythmId) {
        if (store.rhythmPlaying) {
            val targetId = store.playingRhythmId ?: return@LaunchedEffect
            val idx = filtered.indexOfFirst { it.id == targetId }
            if (idx >= 0) {
                listState.scrollToItem(idx + if (showCategoryRow) 1 else 0)
            }
        }
    }

    LazyColumn(
        state = listState,
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
    ) {
        if (showCategoryRow) {
            item(key = "categories") {
                LazyRow(
                    horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                    modifier = Modifier.padding(bottom = TonusTokens.spaceXS),
                ) {
                    items(cats, key = { it.first }) { (key, label) ->
                        FilterChip(
                            selected = store.rhythmCategory == key,
                            onClick = { store.rhythmCategory = key },
                            label = { Text(label, maxLines = 1, softWrap = false) },
                        )
                    }
                }
            }
        }
        items(filtered, key = { it.id }) { pattern ->
            val isSelected = pattern.id == store.selectedRhythmId
            val isPlaying = store.rhythmPlaying && store.playingRhythmId == pattern.id
            OutlinedCard(
                shape = RoundedCornerShape(TonusTokens.radiusMD),
                colors = CardDefaults.outlinedCardColors(
                    containerColor = if (isSelected) cs.secondaryContainer else cs.surfaceContainerLow,
                ),
                border = BorderStroke(
                    width = if (isPlaying || isSelected) TonusTokens.strokeMed else TonusTokens.cardBorder,
                    color = if (isPlaying || isSelected) extra.accentBright else cs.outlineVariant,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(role = Role.Button) { store.selectedRhythmId = pattern.id },
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(TonusTokens.spaceMD),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceSM)) {
                        Text(
                            text = pattern.name.value(store.lang),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                            color = if (isSelected) cs.onSecondaryContainer else cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = pattern.subtitle.value(store.lang),
                            style = MaterialTheme.typography.bodySmall,
                            color = cs.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${pattern.timeSigNum}/${pattern.timeSigDen} · ${pattern.bpm.toInt()} BPM",
                            style = MaterialTheme.typography.labelSmall,
                            fontFamily = FontFamily.Monospace,
                            color = if (isPlaying) extra.accentBright else cs.onSurfaceVariant,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                    FilledTonalIconButton(
                        onClick = { store.toggleRhythmPlayback(pattern) },
                        modifier = Modifier.size(TonusTokens.touchMin),
                    ) {
                        Icon(if (isPlaying) Icons.Rounded.Stop else Icons.Rounded.PlayArrow, contentDescription = if (isPlaying) "Stop" else "Play")
                    }
                }
            }
        }
    }
}

@Composable
private fun RhythmStagePane(
    store: TonusStore,
    pattern: RhythmPatternModel?,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val extra = LocalTonusExtraColors.current
    if (pattern == null) return
    val isPlaying = store.rhythmPlaying && store.playingRhythmId == pattern.id

    Column(
        modifier = modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
    ) {
        OutlinedCard(
            shape = RoundedCornerShape(TonusTokens.radiusLG),
            colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
            border = BorderStroke(
                width = if (isPlaying) TonusTokens.strokeMed else TonusTokens.cardBorder,
                color = if (isPlaying) extra.accentBright else cs.outlineVariant,
            ),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(TonusTokens.spaceXL),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceMD)) {
                        Text(
                            text = pattern.name.value(store.lang),
                            style = MaterialTheme.typography.headlineSmall,
                            fontWeight = FontWeight.Bold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = pattern.subtitle.value(store.lang),
                            style = MaterialTheme.typography.bodyMedium,
                            color = cs.onSurfaceVariant,
                        )
                        Text(
                            text = "${pattern.timeSigNum}/${pattern.timeSigDen} · ${pattern.bpm.toInt()} BPM",
                            style = MaterialTheme.typography.labelLarge,
                            fontFamily = FontFamily.Monospace,
                            color = extra.accentBright,
                            modifier = Modifier.padding(top = TonusTokens.spaceXS),
                        )
                    }
                    Button(
                        onClick = { store.toggleRhythmPlayback(pattern) },
                        modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                    ) {
                        Icon(if (isPlaying) Icons.Rounded.Stop else Icons.Rounded.PlayArrow, contentDescription = null)
                        Spacer(Modifier.width(TonusTokens.spaceXS))
                        Text(
                            text = if (isPlaying) store.t("metronome", "stop", "Stop") else store.t("metronome", "start", "Play"),
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
                RhythmStepStrip(store = store, pattern = pattern, isPlaying = isPlaying, slotHeight = TonusTokens.rhythmStageSlotHeight)
            }
        }
    }
}

@Composable
private fun RhythmCard(
    store: TonusStore,
    pattern: RhythmPatternModel,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme
    val isPlaying = store.rhythmPlaying && store.playingRhythmId == pattern.id

    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        border = BorderStroke(
            width = if (isPlaying) TonusTokens.strokeMed else TonusTokens.cardBorder,
            color = if (isPlaying) extra.accentBright else cs.outlineVariant,
        ),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceLG),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceSM)) {
                    Text(
                        text = store.t("patterns", TonusRhythmSequencer.localizedPatternKey(pattern.id), pattern.name.value(store.lang)),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = pattern.subtitle.value(store.lang),
                        style = MaterialTheme.typography.bodySmall,
                        color = cs.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Column(
                    horizontalAlignment = Alignment.End,
                    modifier = Modifier.padding(end = TonusTokens.spaceSM),
                ) {
                    Text(
                        text = "${pattern.timeSigNum}/${pattern.timeSigDen}",
                        style = MaterialTheme.typography.labelMedium,
                        fontFamily = FontFamily.Monospace,
                        color = cs.onSurfaceVariant,
                        maxLines = 1,
                        softWrap = false,
                    )
                    Text(
                        text = "${pattern.bpm.toInt()} BPM",
                        style = MaterialTheme.typography.labelSmall,
                        fontFamily = FontFamily.Monospace,
                        color = cs.onSurfaceVariant,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
                FilledTonalIconButton(
                    onClick = { store.toggleRhythmPlayback(pattern) },
                    modifier = Modifier.size(TonusTokens.touchMin),
                ) {
                    Icon(if (isPlaying) Icons.Rounded.Stop else Icons.Rounded.PlayArrow, contentDescription = if (isPlaying) "Stop" else "Play")
                }
            }

            RhythmStepStrip(store = store, pattern = pattern, isPlaying = isPlaying, slotHeight = TonusTokens.rhythmSlotHeight)
        }
    }
}

@Composable
private fun RhythmStepStrip(
    store: TonusStore,
    pattern: RhythmPatternModel,
    isPlaying: Boolean,
    slotHeight: androidx.compose.ui.unit.Dp,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme

    // Keep musical step timeline left-to-right regardless of UI locale direction (ar/he).
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
            val wrapToTwoRows = maxWidth < 360.dp && pattern.steps.size > 6
            val rows = if (wrapToTwoRows) {
                pattern.steps.withIndex().chunked(4)
            } else {
                listOf(pattern.steps.withIndex().toList())
            }
            Column(verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS)) {
                rows.forEach { rowSteps ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
                    ) {
                        rowSteps.forEach { (idx, step) ->
                            val active = isPlaying && store.rhythmActiveStep == idx
                            val displayType = if (step.type == "P") "p" else step.type
                            val icon = when (displayType) {
                                "D" -> Icons.Rounded.ArrowDownward
                                "U" -> Icons.Rounded.ArrowUpward
                                "X" -> Icons.Rounded.Close
                                "-" -> Icons.Rounded.Remove
                                else -> null
                            }
                            val tint = when {
                                active -> extra.accentBright
                                step.accent == true -> cs.primary
                                else -> cs.onSurface
                            }
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .height(slotHeight)
                                    .clip(RoundedCornerShape(TonusTokens.radiusSM))
                                    .background(if (active) cs.primary.copy(alpha = 0.22f) else cs.surfaceContainer)
                                    .border(
                                        width = if (active) TonusTokens.strokeMed else TonusTokens.cardBorder,
                                        color = if (active) extra.accentBright else cs.outlineVariant.copy(alpha = 0.4f),
                                        shape = RoundedCornerShape(TonusTokens.radiusSM),
                                    ),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.SpaceEvenly,
                            ) {
                                Text(step.label, style = MaterialTheme.typography.labelSmall, color = cs.onSurfaceVariant, maxLines = 1, softWrap = false)
                                if (icon != null) {
                                    Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(TonusTokens.spaceLG))
                                    Text(displayType, style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.SemiBold, color = cs.onSurfaceVariant, maxLines = 1, softWrap = false)
                                } else {
                                    val roleLabel = when (displayType) {
                                        "~" -> store.t("rhythms", "roleTie", "Tie")
                                        "p" -> store.t("rhythms", "roleThumb", "Thumb")
                                        "i" -> store.t("rhythms", "roleIndex", "Index")
                                        "m" -> store.t("rhythms", "roleMiddle", "Mid")
                                        "a" -> store.t("rhythms", "roleRing", "Ring")
                                        else -> ""
                                    }
                                    Text(
                                        text = displayType,
                                        style = MaterialTheme.typography.titleMedium,
                                        fontWeight = FontWeight.SemiBold,
                                        color = tint,
                                        maxLines = 1,
                                        softWrap = false,
                                    )
                                    if (roleLabel.isNotEmpty()) {
                                        Text(
                                            text = roleLabel,
                                            style = MaterialTheme.typography.labelSmall,
                                            color = cs.onSurfaceVariant,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }
                        if (wrapToTwoRows) {
                            repeat(4 - rowSteps.size) {
                                Spacer(modifier = Modifier.weight(1f))
                            }
                        }
                    }
                }
            }
        }
    }
}
