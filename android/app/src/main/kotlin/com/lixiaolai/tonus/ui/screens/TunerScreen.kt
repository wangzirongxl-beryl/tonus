package com.lixiaolai.tonus.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDropDown
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import com.lixiaolai.tonus.core.TonusMaterialKind
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.compactPresetBadge
import com.lixiaolai.tonus.data.localizedPresetName
import com.lixiaolai.tonus.data.syncEngine
import com.lixiaolai.tonus.ui.components.HeadstockCard
import com.lixiaolai.tonus.ui.components.TunerGaugeCard
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.LocalTonusExtraColors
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
    var sheetOpen by remember { mutableStateOf(false) }

    val activePreset = store.currentPreset
    val activePresetName = activePreset?.let { store.localizedPresetName(it) } ?: "Standard"
    val activeBadge = activePreset?.let { store.compactPresetBadge(it) }.orEmpty()

    OutlinedButton(
        onClick = { sheetOpen = true },
        modifier = modifier.heightIn(min = TonusTokens.touchMin),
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
        if (activeBadge.isNotEmpty()) {
            Spacer(Modifier.width(TonusTokens.spaceXS))
            Text(
                text = activeBadge,
                color = extra.accentBright,
                style = MaterialTheme.typography.labelMedium,
                maxLines = 1,
                softWrap = false,
            )
        }
        Icon(Icons.Rounded.ArrowDropDown, contentDescription = null)
    }

    if (sheetOpen) {
        TuningPickerModalSheet(
            store = store,
            onDismiss = { sheetOpen = false },
        )
    }
}

@Composable
private fun TunerPresetRail(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        modifier = modifier,
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
    ) {
        TuningPickerContent(
            store = store,
            onDismiss = null,
            modifier = Modifier.fillMaxSize(),
        )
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
