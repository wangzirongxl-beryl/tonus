package com.lixiaolai.tonus.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDropDown
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lixiaolai.tonus.core.TonusAccidentalKind
import com.lixiaolai.tonus.core.TonusHeadstockStyle
import com.lixiaolai.tonus.core.TonusLang
import com.lixiaolai.tonus.core.TonusMaterialKind
import com.lixiaolai.tonus.core.TonusTemperamentKind
import com.lixiaolai.tonus.core.TonusThemeId
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.saveState
import com.lixiaolai.tonus.data.syncEngine
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.TonusTokens
import com.lixiaolai.tonus.ui.theme.extraColorsFor
import kotlin.math.roundToInt

@Composable
fun SettingsScreen(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    BoxWithConstraints(
        modifier = modifier.fillMaxSize(),
        contentAlignment = Alignment.TopCenter,
    ) {
        val isTwoPane = resolveContentPaneCount(maxWidth.value) >= 2
        val outerPad = if (isTwoPane) TonusTokens.spaceXL else TonusTokens.spaceLG

        if (isTwoPane) {
            Row(
                modifier = Modifier
                    .widthIn(max = TonusTokens.settingsTwoPaneMaxWidth)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(outerPad),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
                verticalAlignment = Alignment.Top,
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    SettingsAppearanceCard(store)
                    SettingsInstrumentCard(store)
                }
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    SettingsTuningCard(store)
                    SettingsFeedbackCard(store)
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .widthIn(max = TonusTokens.settingsMaxWidth)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(outerPad),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
            ) {
                SettingsAppearanceCard(store)
                SettingsInstrumentCard(store)
                SettingsTuningCard(store)
                SettingsFeedbackCard(store)
            }
        }
    }
}

@Composable
fun SettingsBookStartPane(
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
        SettingsAppearanceCard(store)
        SettingsInstrumentCard(store)
    }
}

@Composable
fun SettingsBookEndPane(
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
        SettingsTuningCard(store)
        SettingsFeedbackCard(store)
    }
}

@Composable
private fun SettingsAppearanceCard(store: TonusStore) {
    val cs = MaterialTheme.colorScheme
    var languageMenuExpanded by remember { mutableStateOf(false) }
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(store.t("settings", "language", "Language"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Box(modifier = Modifier.fillMaxWidth()) {
                OutlinedButton(
                    onClick = { languageMenuExpanded = true },
                    modifier = Modifier.fillMaxWidth().heightIn(min = TonusTokens.touchMin),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(store.lang.nativeName, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Icon(Icons.Rounded.ArrowDropDown, contentDescription = null)
                    }
                }
                DropdownMenu(
                    expanded = languageMenuExpanded,
                    onDismissRequest = { languageMenuExpanded = false },
                ) {
                    TonusLang.entries.forEach { lg ->
                        DropdownMenuItem(
                            text = { Text(lg.nativeName) },
                            onClick = {
                                languageMenuExpanded = false
                                store.lang = lg
                                store.saveState()
                            },
                        )
                    }
                }
            }

            Text(store.t("settings", "theme", "Theme"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Column(verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM)) {
                TonusThemeId.entries.chunked(2).forEach { pair ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                    ) {
                        pair.forEach { th ->
                            val selected = store.themeId == th
                            val sw = extraColorsFor(th)
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .heightIn(min = TonusTokens.touchMin)
                                    .clip(RoundedCornerShape(TonusTokens.radiusSM))
                                    .background(if (selected) sw.swatch.copy(alpha = 0.22f) else cs.surfaceContainer)
                                    .border(
                                        width = if (selected) TonusTokens.strokeMed else TonusTokens.cardBorder,
                                        color = if (selected) sw.accentBright else cs.outlineVariant,
                                        shape = RoundedCornerShape(TonusTokens.radiusSM),
                                    )
                                    .clickable(role = Role.Button) {
                                        store.themeId = th
                                        store.saveState()
                                    }
                                    .padding(horizontal = TonusTokens.spaceMD, vertical = TonusTokens.spaceXS),
                                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(Modifier.size(TonusTokens.spaceMD).clip(CircleShape).background(sw.swatch))
                                Text(
                                    text = store.t("themes", th.id, th.id.replaceFirstChar { it.uppercase() }),
                                    style = MaterialTheme.typography.labelLarge,
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }

            ToggleRow(
                title = "Material You Dynamic Color",
                checked = store.dynamicColor,
                onCheckedChange = {
                    store.dynamicColor = it
                    store.saveState()
                },
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsInstrumentCard(store: TonusStore) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(store.t("settings", "headstockStyle", "Headstock Style"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Column(verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM)) {
                TonusHeadstockStyle.entries.chunked(2).forEach { pair ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                    ) {
                        pair.forEach { hs ->
                            FilterChip(
                                selected = store.headstockStyle == hs,
                                onClick = {
                                    store.headstockStyle = hs
                                    store.saveState()
                                },
                                label = { Text(store.t("headstock", hs.id, hs.id.replaceFirstChar { it.uppercase() }), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }

            ToggleRow(
                title = store.t("settings", "leftHandedTitle", "Left-Handed Mirror"),
                checked = store.leftHanded,
                onCheckedChange = {
                    store.leftHanded = it
                    store.saveState()
                },
            )

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                FilterChip(
                    selected = store.stringMaterial == TonusMaterialKind.STEEL,
                    onClick = {
                        store.stringMaterial = TonusMaterialKind.STEEL
                        store.syncEngine()
                    },
                    label = { Text(store.t("settings", "stringSteel", "Steel"), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                )
                FilterChip(
                    selected = store.stringMaterial == TonusMaterialKind.NYLON,
                    onClick = {
                        store.stringMaterial = TonusMaterialKind.NYLON
                        store.syncEngine()
                    },
                    label = { Text(store.t("settings", "stringNylon", "Nylon"), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsTuningCard(store: TonusStore) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(store.t("settings", "a4Title", "A4 Reference & Temperament"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Text("A4 ${store.a4Hz.roundToInt()} Hz", style = MaterialTheme.typography.bodyMedium, fontFamily = FontFamily.Monospace)
            Slider(
                value = store.a4Hz.toFloat(),
                onValueChange = {
                    store.a4Hz = it.toDouble()
                    store.syncEngine()
                },
                valueRange = 415f..466f,
            )

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                listOf(
                    TonusTemperamentKind.EQUAL to store.t("settings", "tempEqual", "Equal"),
                    TonusTemperamentKind.JUST to store.t("settings", "tempJust", "Just"),
                    TonusTemperamentKind.PYTHAGOREAN to store.t("settings", "tempPythagorean", "Pythagorean"),
                    TonusTemperamentKind.MEANTONE to store.t("settings", "tempMeantone", "Meantone"),
                    TonusTemperamentKind.SWEETENED to store.t("settings", "tempSweetened", "Sweetened"),
                ).forEach { (temp, label) ->
                    FilterChip(
                        selected = store.temperament == temp,
                        onClick = {
                            store.temperament = temp
                            store.syncEngine()
                        },
                        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                listOf(
                    TonusAccidentalKind.AUTO to store.t("settings", "accAuto", "Auto"),
                    TonusAccidentalKind.SHARPS to store.t("settings", "accSharps", "Sharps (#)"),
                    TonusAccidentalKind.FLATS to store.t("settings", "accFlats", "Flats (b)"),
                ).forEach { (acc, label) ->
                    FilterChip(
                        selected = store.accidentalPref == acc,
                        onClick = {
                            store.accidentalPref = acc
                            store.syncEngine()
                        },
                        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsFeedbackCard(store: TonusStore) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(store.t("settings", "toleranceTitle", "Detection & Feedback"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                listOf(
                    2.0 to store.t("settings", "tolTight", "±2 Pro"),
                    4.0 to store.t("settings", "tolNormal", "±4 Std"),
                    6.0 to store.t("settings", "tolWide", "±6 Easy"),
                ).forEach { (tol, label) ->
                    FilterChip(
                        selected = store.toleranceCents == tol,
                        onClick = {
                            store.toleranceCents = tol
                            store.syncEngine()
                        },
                        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
            ToggleRow(
                title = store.t("settings", "chimeTitle", "In-Tune Chime"),
                checked = store.soundEnabled,
                onCheckedChange = {
                    store.soundEnabled = it
                    store.syncEngine()
                },
            )
            Text("${store.t("settings", "chimeBlankTitle", "Chime Blank")} ${store.chimeBlankMs} ms", style = MaterialTheme.typography.bodyMedium, fontFamily = FontFamily.Monospace)
            Slider(
                value = store.chimeBlankMs.toFloat(),
                onValueChange = {
                    store.chimeBlankMs = it.roundToInt()
                    store.syncEngine()
                },
                valueRange = 0f..1800f,
            )
            ToggleRow(
                title = store.t("settings", "hapticsTitle", "Haptic Pulse"),
                checked = store.hapticsEnabled,
                onCheckedChange = {
                    store.hapticsEnabled = it
                    store.saveState()
                },
            )
            ToggleRow(
                title = store.t("metronome", "trainer", "BPM Ramp Trainer"),
                checked = store.trainerEnabled,
                onCheckedChange = {
                    store.trainerEnabled = it
                    store.syncEngine()
                },
            )
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                OutlinedButton(
                    onClick = {
                        store.tunedStrings = emptySet()
                        store.saveState()
                    },
                    modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                ) {
                    Text(store.t("settings", "resetTuned", "Reset tuned markers"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

@Composable
private fun ToggleRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = TonusTokens.touchMin),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.bodyLarge,
            modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceSM),
        )
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
