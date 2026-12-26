package com.lixiaolai.tonus.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Remove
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.lixiaolai.tonus.core.SeedChordModel
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.recomputeChords
import com.lixiaolai.tonus.data.saveState
import com.lixiaolai.tonus.data.strumChord
import com.lixiaolai.tonus.data.strumSolvedVoicing
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.LocalTonusExtraColors
import com.lixiaolai.tonus.ui.theme.TonusTokens

private fun chordCategories(store: TonusStore): List<Pair<String, String>> = listOf(
    "all" to store.t("chords", "all", "All"),
    "major" to store.t("chords", "major", "Major"),
    "minor" to store.t("chords", "minor", "Minor"),
    "seventh" to store.t("chords", "seventh", "7th"),
    "open" to store.t("chords", "open", "Color"),
)

@Composable
fun ChordsScreen(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val filtered = if (store.chordCategory == "all") store.chords else store.chords.filter { it.category == store.chordCategory }
    val selected = store.chords.firstOrNull { it.id == store.selectedChordId } ?: store.chords.firstOrNull()

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val paneCount = resolveContentPaneCount(maxWidth.value)
        val isWideTriple = paneCount >= 3
        val isTwoPane = paneCount >= 2
        val isCompact = maxWidth < 600.dp

        if (isWideTriple) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(TonusTokens.spaceXL),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
            ) {
                ChordCategoryRail(
                    store = store,
                    modifier = Modifier.width(TonusTokens.categoryRailWidth).fillMaxHeight(),
                )
                ChordLibraryPane(
                    store = store,
                    filtered = filtered,
                    showCategoryRow = false,
                    isCompact = false,
                    modifier = Modifier.weight(1.15f).fillMaxHeight(),
                )
                ChordInspectorPane(
                    store = store,
                    selected = selected,
                    modifier = Modifier.weight(0.95f).fillMaxHeight(),
                )
            }
        } else if (isTwoPane) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(TonusTokens.spaceLG),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
            ) {
                ChordLibraryPane(
                    store = store,
                    filtered = filtered,
                    showCategoryRow = true,
                    isCompact = false,
                    modifier = Modifier.weight(1.12f).fillMaxHeight(),
                )
                ChordInspectorPane(
                    store = store,
                    selected = selected,
                    modifier = Modifier.weight(0.88f).fillMaxHeight(),
                )
            }
        } else {
            val isUkulele = store.currentPreset?.instrument == "ukulele"
            LazyVerticalGrid(
                columns = GridCells.Adaptive(minSize = TonusTokens.chordCardMinWidth),
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(TonusTokens.spaceLG),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
            ) {
                item(key = "header", span = { GridItemSpan(maxLineSpan) }) {
                    ChordFilterHeader(store = store, isCompact = isCompact, showCategories = true)
                }
                if (isUkulele) {
                    item(key = "uke-chord-chips", span = { GridItemSpan(maxLineSpan) }) {
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM)) {
                            items(filtered, key = { it.id }) { chord ->
                                FilterChip(
                                    selected = chord.id == store.selectedChordId,
                                    onClick = { store.strumChord(chord) },
                                    label = { Text(chord.name, maxLines = 1, softWrap = false) },
                                )
                            }
                        }
                    }
                    if (selected != null && store.solvedVoicings.isNotEmpty()) {
                        item(key = "uke-voicings-panel", span = { GridItemSpan(maxLineSpan) }) {
                            SolvedVoicingsPanel(store = store, chord = selected)
                        }
                    }
                } else {
                    if (store.capoFret > 0 && selected != null && store.solvedVoicings.isNotEmpty()) {
                        item(key = "capo-panel", span = { GridItemSpan(maxLineSpan) }) {
                            SolvedVoicingsPanel(store = store, chord = selected)
                        }
                    }
                    items(filtered, key = { it.id }) { chord ->
                        ChordCard(store = store, chord = chord)
                    }
                    if (store.capoFret == 0 && selected != null && store.solvedVoicings.isNotEmpty()) {
                        item(key = "voicings-panel", span = { GridItemSpan(maxLineSpan) }) {
                            SolvedVoicingsPanel(store = store, chord = selected)
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun ChordsBookStartPane(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val filtered = if (store.chordCategory == "all") store.chords else store.chords.filter { it.category == store.chordCategory }
    ChordLibraryPane(
        store = store,
        filtered = filtered,
        showCategoryRow = true,
        isCompact = true,
        modifier = modifier.fillMaxSize().padding(TonusTokens.spaceMD),
    )
}

@Composable
fun ChordsBookEndPane(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val selected = store.chords.firstOrNull { it.id == store.selectedChordId } ?: store.chords.firstOrNull()
    ChordInspectorPane(
        store = store,
        selected = selected,
        modifier = modifier.fillMaxSize().padding(TonusTokens.spaceMD),
    )
}

@Composable
private fun ChordCategoryRail(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val extra = LocalTonusExtraColors.current
    val cats = chordCategories(store)
    OutlinedCard(
        modifier = modifier,
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            Text(
                text = store.t("nav", "chords", "Chords"),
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
                    val selected = store.chordCategory == key
                    Surface(
                        shape = RoundedCornerShape(TonusTokens.radiusSM),
                        color = if (selected) cs.secondaryContainer else cs.surfaceContainerLow,
                        border = if (selected) BorderStroke(TonusTokens.cardBorder, extra.accentBright) else null,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = TonusTokens.touchMin)
                            .clickable(role = Role.Button) { store.chordCategory = key },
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
private fun ChordFilterHeader(
    store: TonusStore,
    isCompact: Boolean,
    showCategories: Boolean,
) {
    val cats = chordCategories(store)
    val capoControls: @Composable () -> Unit = {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
        ) {
            FilledTonalIconButton(
                onClick = {
                    store.capoFret = (store.capoFret - 1).coerceAtLeast(0)
                    store.recomputeChords()
                    store.saveState()
                },
                modifier = Modifier.size(TonusTokens.touchMin),
            ) {
                Icon(Icons.Rounded.Remove, contentDescription = "Decrease capo")
            }
            Text(
                text = "${store.t("chords", "capo", "Capo")} ${store.capoFret}",
                style = MaterialTheme.typography.titleSmall,
                fontFamily = FontFamily.Monospace,
                maxLines = 1,
                softWrap = false,
            )
            FilledTonalIconButton(
                onClick = {
                    store.capoFret = (store.capoFret + 1).coerceAtMost(7)
                    store.recomputeChords()
                    store.saveState()
                },
                modifier = Modifier.size(TonusTokens.touchMin),
            ) {
                Icon(Icons.Rounded.Add, contentDescription = "Increase capo")
            }
        }
    }
    if (!showCategories) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            capoControls()
        }
    } else if (isCompact) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
        ) {
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
            ) {
                cats.forEach { (key, label) ->
                    FilterChip(
                        selected = store.chordCategory == key,
                        onClick = { store.chordCategory = key },
                        label = { Text(label, maxLines = 1, softWrap = false) },
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                capoControls()
            }
        }
    } else {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FlowRow(
                modifier = Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
            ) {
                cats.forEach { (key, label) ->
                    FilterChip(
                        selected = store.chordCategory == key,
                        onClick = { store.chordCategory = key },
                        label = { Text(label, maxLines = 1, softWrap = false) },
                    )
                }
            }
            capoControls()
        }
    }
}

@Composable
private fun ChordLibraryPane(
    store: TonusStore,
    filtered: List<SeedChordModel>,
    showCategoryRow: Boolean,
    isCompact: Boolean,
    modifier: Modifier = Modifier,
) {
    val isUkulele = store.currentPreset?.instrument == "ukulele"
    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = TonusTokens.chordGridMinWidth),
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
    ) {
        item(key = "header", span = { GridItemSpan(maxLineSpan) }) {
            ChordFilterHeader(store = store, isCompact = isCompact, showCategories = showCategoryRow)
        }
        if (isUkulele) {
            items(filtered, key = { it.id }) { chord ->
                val cs = MaterialTheme.colorScheme
                val extra = LocalTonusExtraColors.current
                val isSelected = chord.id == store.selectedChordId
                OutlinedCard(
                    shape = RoundedCornerShape(TonusTokens.radiusMD),
                    colors = CardDefaults.outlinedCardColors(
                        containerColor = if (isSelected) cs.secondaryContainer else cs.surfaceContainerLow,
                    ),
                    border = BorderStroke(
                        width = if (isSelected) TonusTokens.strokeMed else TonusTokens.cardBorder,
                        color = if (isSelected) extra.accentBright else cs.outlineVariant,
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = TonusTokens.touchMin)
                        .clickable(role = Role.Button) { store.strumChord(chord) },
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(TonusTokens.spaceMD),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = chord.name,
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold,
                            color = if (isSelected) extra.accentBright else cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(Icons.AutoMirrored.Rounded.VolumeUp, contentDescription = null, tint = cs.onSurfaceVariant, modifier = Modifier.size(TonusTokens.spaceLG))
                    }
                }
            }
        } else {
            items(filtered, key = { it.id }) { chord ->
                ChordCard(store = store, chord = chord)
            }
        }
    }
}

@Composable
private fun ChordInspectorPane(
    store: TonusStore,
    selected: SeedChordModel?,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val extra = LocalTonusExtraColors.current
    val isUkulele = store.currentPreset?.instrument == "ukulele"

    Column(
        modifier = modifier.verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
    ) {
        if (selected != null) {
            val activeVoicing = store.solvedVoicings.firstOrNull()
            OutlinedCard(
                shape = RoundedCornerShape(TonusTokens.radiusLG),
                colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(TonusTokens.spaceXL),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceSM)) {
                            Text(
                                text = selected.name,
                                style = MaterialTheme.typography.headlineMedium,
                                fontWeight = FontWeight.Bold,
                                color = extra.accentBright,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "${store.t("chords", "capo", "Capo")} ${store.capoFret}",
                                style = MaterialTheme.typography.labelMedium,
                                fontFamily = FontFamily.Monospace,
                                color = cs.onSurfaceVariant,
                            )
                        }
                        Button(
                            onClick = {
                                if (activeVoicing != null) {
                                    store.strumSolvedVoicing(activeVoicing)
                                } else {
                                    store.strumChord(selected)
                                }
                            },
                            modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                        ) {
                            Icon(Icons.AutoMirrored.Rounded.VolumeUp, contentDescription = null, modifier = Modifier.size(TonusTokens.iconSmall))
                            Spacer(Modifier.width(TonusTokens.spaceXS))
                            Text(store.t("nav", "playChord", "Play"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }

                    if (!isUkulele) {
                        if (activeVoicing != null) {
                            ChordDiagramCanvas(
                                frets = activeVoicing.frets,
                                baseFret = activeVoicing.baseFret,
                                barreFret = activeVoicing.barreFret,
                                barreFrom = activeVoicing.barreFromString,
                                barreTo = activeVoicing.barreToString,
                                diagramCapo = store.capoFret,
                            )
                        } else {
                            ChordDiagramCanvas(
                                frets = selected.frets,
                                baseFret = selected.baseFret,
                                barreFret = selected.barre?.fret ?: 0,
                                barreFrom = selected.barre?.fromString ?: 0,
                                barreTo = selected.barre?.toString ?: (selected.frets.size - 1).coerceAtLeast(0),
                                diagramCapo = 0,
                            )
                        }
                    }

                    if (!isUkulele) {
                        Text(
                            text = selected.tip.value(store.lang),
                            style = MaterialTheme.typography.bodyMedium,
                            color = cs.onSurfaceVariant,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }

            if (store.solvedVoicings.isNotEmpty()) {
                SolvedVoicingsPanel(store = store, chord = selected)
            }
        }
    }
}

@Composable
private fun ChordCard(
    store: TonusStore,
    chord: SeedChordModel,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme
    val isSelected = chord.id == store.selectedChordId

    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        border = BorderStroke(
            width = if (isSelected) TonusTokens.strokeMed else TonusTokens.cardBorder,
            color = if (isSelected) extra.accentBright else cs.outlineVariant,
        ),
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button) { store.strumChord(chord) },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceMD),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = chord.name,
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                    color = if (isSelected) extra.accentBright else cs.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceXS),
                )
                Icon(
                    Icons.AutoMirrored.Rounded.VolumeUp,
                    contentDescription = null,
                    tint = cs.onSurfaceVariant,
                    modifier = Modifier.size(TonusTokens.spaceLG),
                )
            }
            ChordDiagramCanvas(
                frets = chord.frets,
                baseFret = chord.baseFret,
                barreFret = chord.barre?.fret ?: 0,
                barreFrom = chord.barre?.fromString ?: 0,
                barreTo = chord.barre?.toString ?: (chord.frets.size - 1).coerceAtLeast(0),
                diagramCapo = 0,
            )
            Text(
                text = chord.tip.value(store.lang),
                style = MaterialTheme.typography.labelSmall,
                color = cs.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun SolvedVoicingsPanel(
    store: TonusStore,
    chord: SeedChordModel,
) {
    val cs = MaterialTheme.colorScheme
    val isRtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val voicingListState = rememberLazyListState()
    val canScrollForward by remember { derivedStateOf { voicingListState.canScrollForward } }

    LaunchedEffect(chord.id, store.capoFret) {
        voicingListState.scrollToItem(0)
    }

    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceLG),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(
                text = "${chord.name} — ${store.t("chords", "capo", "Capo")} ${store.capoFret}",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            val cardBg = cs.surfaceContainerLow
            Box(modifier = Modifier.fillMaxWidth()) {
                LazyRow(
                    state = voicingListState,
                    horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                    contentPadding = PaddingValues(end = TonusTokens.spaceLG),
                ) {
                    items(store.solvedVoicings, key = { it.id }) { v ->
                        val minFretted = v.frets.filter { it > store.capoFret }.minOrNull()
                        val fretUnit = store.t("chords", "fretShort", "fr")
                        val posLabel = if (store.capoFret > 0) {
                            "${maxOf(store.capoFret + 1, minFretted ?: (store.capoFret + 1))}$fretUnit"
                        } else if (v.baseFret <= 1) {
                            store.t("chords", "openPosition", "Open")
                        } else {
                            "${v.baseFret}$fretUnit"
                        }
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
                            modifier = Modifier
                                .clip(RoundedCornerShape(TonusTokens.radiusSM))
                                .background(cs.surfaceContainer)
                                .clickable(role = Role.Button) { store.strumSolvedVoicing(v) }
                                .padding(TonusTokens.spaceSM),
                        ) {
                            ChordDiagramCanvas(
                                frets = v.frets,
                                baseFret = v.baseFret,
                                barreFret = v.barreFret,
                                barreFrom = v.barreFromString,
                                barreTo = v.barreToString,
                                diagramCapo = store.capoFret,
                            )
                            Text(
                                text = posLabel,
                                style = MaterialTheme.typography.labelSmall,
                                fontFamily = FontFamily.Monospace,
                                color = cs.onSurfaceVariant,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                }
                if (canScrollForward) {
                    val fadeBrush = if (isRtl) {
                        Brush.horizontalGradient(0.0f to cardBg, 0.14f to Color.Transparent)
                    } else {
                        Brush.horizontalGradient(0.86f to Color.Transparent, 1.0f to cardBg)
                    }
                    Box(modifier = Modifier.matchParentSize().background(fadeBrush))
                }
            }
        }
    }
}

@Composable
private fun ChordDiagramCanvas(
    frets: List<Int>,
    baseFret: Int,
    barreFret: Int,
    barreFrom: Int,
    barreTo: Int,
    diagramCapo: Int,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme
    val measurer = rememberTextMeasurer()
    val sCount = frets.size.coerceAtLeast(4)
    val minFretted = frets.filter { it > diagramCapo }.minOrNull()
    val effectiveBase = if (diagramCapo > 0) {
        maxOf(diagramCapo + 1, minFretted ?: (diagramCapo + 1))
    } else {
        baseFret.coerceAtLeast(1)
    }
    val showNut = diagramCapo == 0 && baseFret <= 1
    val labelStyle = TextStyle(fontSize = TonusTokens.microLabelFont, color = cs.onSurfaceVariant)
    val muteStyle = TextStyle(fontSize = TonusTokens.microLabelFont, fontWeight = FontWeight.Bold, color = cs.onSurfaceVariant)
    val dotColor = extra.accentBright
    val barreColor = cs.primary.copy(alpha = 0.42f)
    val nutColor = cs.onSurface
    val gridColor = cs.outlineVariant

    Canvas(
        modifier = Modifier
            .width(TonusTokens.chordDiagramWidth)
            .height(TonusTokens.chordDiagramHeight),
    ) {
        val leftPad = 32.dp.toPx()
        val topPad = 18.dp.toPx()
        val gridW = size.width - leftPad - 8.dp.toPx()
        val gridH = size.height - topPad - 8.dp.toPx()
        val stringDx = gridW / (sCount - 1).coerceAtLeast(1)
        val fretDy = gridH / TonusTokens.chordFretCount

        drawLine(
            color = nutColor,
            start = Offset(leftPad, topPad),
            end = Offset(leftPad + gridW, topPad),
            strokeWidth = if (showNut) 4.dp.toPx() else 1.dp.toPx(),
        )
        if (!showNut) {
            val res = measurer.measure("${effectiveBase}fr", style = labelStyle)
            drawText(res, topLeft = Offset(0f, topPad + fretDy * 0.5f - res.size.height * 0.5f))
        }
        for (f in 1..TonusTokens.chordFretCount) {
            val y = topPad + f * fretDy
            drawLine(color = gridColor, start = Offset(leftPad, y), end = Offset(leftPad + gridW, y), strokeWidth = 1.dp.toPx())
        }
        for (s in 0 until sCount) {
            val x = leftPad + s * stringDx
            drawLine(color = gridColor, start = Offset(x, topPad), end = Offset(x, topPad + gridH), strokeWidth = 1.dp.toPx())
        }
        if (barreFret > 0) {
            val bStart = barreFrom.coerceIn(0, sCount - 1)
            val bEnd = barreTo.coerceIn(bStart, sCount - 1)
            val rel = (barreFret - effectiveBase + 1).coerceIn(1, TonusTokens.chordFretCount)
            val by = topPad + (rel - 0.5f) * fretDy - 8.dp.toPx()
            val bx = leftPad + bStart * stringDx - 4.dp.toPx()
            val bw = (bEnd - bStart) * stringDx + 8.dp.toPx()
            drawRoundRect(
                color = barreColor,
                topLeft = Offset(bx, by),
                size = Size(bw, 16.dp.toPx()),
                cornerRadius = CornerRadius(8.dp.toPx()),
            )
        }
        frets.take(sCount).forEachIndexed { s, fret ->
            val x = leftPad + s * stringDx
            when {
                fret < 0 -> {
                    val res = measurer.measure("×", style = muteStyle)
                    drawText(res, topLeft = Offset(x - res.size.width * 0.5f, 1.dp.toPx()))
                }
                (diagramCapo == 0 && fret == 0) || (diagramCapo > 0 && fret == diagramCapo) -> {
                    drawCircle(
                        color = dotColor,
                        radius = 4.dp.toPx(),
                        center = Offset(x, 8.dp.toPx()),
                        style = Stroke(width = TonusTokens.strokeThin.toPx()),
                    )
                }
                else -> {
                    val rel = (fret - effectiveBase + 1).coerceIn(1, TonusTokens.chordFretCount)
                    val y = topPad + (rel - 0.5f) * fretDy
                    drawCircle(color = dotColor, radius = 8.dp.toPx(), center = Offset(x, y))
                }
            }
        }
    }
}
