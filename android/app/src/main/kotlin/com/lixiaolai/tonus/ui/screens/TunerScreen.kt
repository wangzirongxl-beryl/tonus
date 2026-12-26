package com.lixiaolai.tonus.ui.screens

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDropDown
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lixiaolai.tonus.core.TonusMaterialKind
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.recomputeChords
import com.lixiaolai.tonus.data.syncEngine
import com.lixiaolai.tonus.ui.components.HeadstockCard
import com.lixiaolai.tonus.ui.components.TunerGaugeCard
import com.lixiaolai.tonus.ui.theme.LocalTonusExtraColors
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.TonusTokens

@Composable
fun TunerScreen(
    store: TonusStore,
    onToggleMic: () -> Unit,
    modifier: Modifier = Modifier,
) {
    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val paneCount = resolveContentPaneCount(maxWidth.value)
        val isWideTriple = paneCount >= 3
        val isTwoPane = paneCount >= 2
        val outerPad = if (isTwoPane) TonusTokens.spaceXL else TonusTokens.spaceLG

        if (isWideTriple) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(outerPad),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
            ) {
                TunerPresetRail(
                    store = store,
                    modifier = Modifier.width(TonusTokens.presetRailWidth).fillMaxHeight(),
                )
                Column(
                    modifier = Modifier
                        .weight(1.15f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    MaterialToggleRow(store = store)
                    TunerGaugeCard(
                        store = store,
                        onToggleMic = onToggleMic,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    TunerAudioError(store)
                }
                Column(
                    modifier = Modifier
                        .weight(0.95f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    HeadstockCard(
                        store = store,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(outerPad),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TunerPresetDropdown(
                        store = store,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (isTwoPane) {
                        Spacer(Modifier.width(TonusTokens.spaceMD))
                        MaterialToggleRow(store = store)
                    }
                }

                if (isTwoPane) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
                        verticalAlignment = Alignment.Top,
                    ) {
                        TunerGaugeCard(
                            store = store,
                            onToggleMic = onToggleMic,
                            modifier = Modifier.weight(1.1f),
                        )
                        HeadstockCard(
                            store = store,
                            modifier = Modifier.weight(0.9f),
                        )
                    }
                } else {
                    TunerGaugeCard(
                        store = store,
                        onToggleMic = onToggleMic,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    HeadstockCard(
                        store = store,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                TunerAudioError(store)
            }
        }
    }
}

@Composable
fun TunerBookStartPane(
    store: TonusStore,
    onToggleMic: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(TonusTokens.spaceLG),
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
    ) {
        TunerPresetDropdown(store = store, modifier = Modifier.fillMaxWidth())
        TunerGaugeCard(store = store, onToggleMic = onToggleMic, modifier = Modifier.fillMaxWidth())
        TunerAudioError(store)
    }
}

@Composable
fun TunerBookEndPane(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(TonusTokens.spaceLG),
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
    ) {
        MaterialToggleRow(store = store)
        HeadstockCard(store = store, modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun TunerPresetDropdown(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val extra = LocalTonusExtraColors.current
    var presetMenuOpen by remember { mutableStateOf(false) }

    Box(modifier = modifier) {
        val activePreset = store.currentPreset
        val activePresetName = activePreset?.name?.value(store.lang)?.replace(" (Low B0)", "") ?: "Standard"
        val activeShort = activePreset?.shortName.orEmpty().let { sn ->
            if (activePreset?.instrument == "bass") sn.replaceFirst("Bass ", "") else sn
        }
        OutlinedButton(
            onClick = { presetMenuOpen = true },
            modifier = Modifier.heightIn(min = TonusTokens.touchMin),
        ) {
            Icon(Icons.Rounded.Tune, contentDescription = null)
            Spacer(Modifier.width(TonusTokens.spaceXS))
            Text(
                text = activePresetName,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (activeShort.isNotEmpty()) {
                Spacer(Modifier.width(TonusTokens.spaceXS))
                Text(
                    text = activeShort,
                    color = extra.accentBright,
                    style = MaterialTheme.typography.labelMedium,
                    maxLines = 1,
                    softWrap = false,
                )
            }
            Icon(Icons.Rounded.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(
            expanded = presetMenuOpen,
            onDismissRequest = { presetMenuOpen = false },
        ) {
            store.presets.forEach { preset ->
                val cleanName = preset.name.value(store.lang).replace(" (Low B0)", "")
                val cleanShort = if (preset.instrument == "bass") preset.shortName.replaceFirst("Bass ", "") else preset.shortName
                DropdownMenuItem(
                    text = { Text("$cleanName ($cleanShort)") },
                    onClick = {
                        store.selectedPresetId = preset.id
                        store.selectedStringIndex = 0
                        store.tunedStrings = emptySet()
                        store.recomputeChords()
                        store.syncEngine()
                        presetMenuOpen = false
                    },
                )
            }
        }
    }
}

@Composable
private fun TunerPresetRail(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    val extra = LocalTonusExtraColors.current

    OutlinedCard(
        modifier = modifier,
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            Text(
                text = store.t("settings", "instrumentSection", "Presets"),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(horizontal = TonusTokens.spaceLG, vertical = TonusTokens.spaceMD),
            )
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = TonusTokens.spaceSM, vertical = TonusTokens.spaceXS),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
            ) {
                items(store.presets, key = { it.id }) { preset ->
                    val isSelected = preset.id == store.selectedPresetId
                    val cleanName = preset.name.value(store.lang).replace(" (Low B0)", "")
                    val cleanShort = if (preset.instrument == "bass") preset.shortName.replaceFirst("Bass ", "") else preset.shortName
                    Surface(
                        shape = RoundedCornerShape(TonusTokens.radiusSM),
                        color = if (isSelected) cs.secondaryContainer else cs.surfaceContainerLow,
                        border = if (isSelected) BorderStroke(TonusTokens.cardBorder, extra.accentBright) else null,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = TonusTokens.touchMin)
                            .selectable(
                                selected = isSelected,
                                role = Role.Button,
                                onClick = {
                                    store.selectedPresetId = preset.id
                                    store.selectedStringIndex = 0
                                    store.tunedStrings = emptySet()
                                    store.recomputeChords()
                                    store.syncEngine()
                                },
                            ),
                    ) {
                        Column(
                            modifier = Modifier.padding(horizontal = TonusTokens.spaceMD, vertical = TonusTokens.spaceSM),
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Text(
                                text = cleanName,
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal,
                                color = if (isSelected) cs.onSecondaryContainer else cs.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = cleanShort,
                                style = MaterialTheme.typography.labelSmall,
                                color = if (isSelected) extra.accentBright else cs.onSurfaceVariant,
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
private fun MaterialToggleRow(store: TonusStore) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceXS),
    ) {
        FilterChip(
            selected = store.stringMaterial == TonusMaterialKind.STEEL,
            onClick = {
                store.stringMaterial = TonusMaterialKind.STEEL
                store.syncEngine()
            },
            label = { Text(store.t("settings", "stringSteel", "Steel"), maxLines = 1, softWrap = false) },
        )
        FilterChip(
            selected = store.stringMaterial == TonusMaterialKind.NYLON,
            onClick = {
                store.stringMaterial = TonusMaterialKind.NYLON
                store.syncEngine()
            },
            label = { Text(store.t("settings", "stringNylon", "Nylon"), maxLines = 1, softWrap = false) },
        )
    }
}

@Composable
private fun TunerAudioError(store: TonusStore) {
    store.audioErrorMessage?.let { err ->
        Text(
            text = err,
            color = MaterialTheme.colorScheme.error,
            style = MaterialTheme.typography.bodySmall,
        )
    }
}
