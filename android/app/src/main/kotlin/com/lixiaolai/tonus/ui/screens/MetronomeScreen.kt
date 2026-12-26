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
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lixiaolai.tonus.core.TonusBpmRef
import com.lixiaolai.tonus.core.TonusMetroVoice
import com.lixiaolai.tonus.data.TonusStore
import com.lixiaolai.tonus.data.resetMetronome
import com.lixiaolai.tonus.data.syncEngine
import com.lixiaolai.tonus.data.tapTempo
import com.lixiaolai.tonus.data.toggleMetronome
import com.lixiaolai.tonus.ui.resolveContentPaneCount
import com.lixiaolai.tonus.ui.theme.LocalTonusExtraColors
import com.lixiaolai.tonus.ui.theme.TonusTokens
import kotlin.math.roundToInt

@Composable
fun MetronomeScreen(
    store: TonusStore,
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
                    .verticalScroll(rememberScrollState())
                    .padding(outerPad),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
                verticalAlignment = Alignment.Top,
            ) {
                MetronomeHeroCard(store = store, modifier = Modifier.weight(1.1f))
                Column(
                    modifier = Modifier.weight(1.0f),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    MetronomeBeatDotsCard(store = store)
                    MetronomeSignatureCard(store = store)
                }
                Column(
                    modifier = Modifier.weight(0.9f),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    MetronomeSoundCard(store = store)
                    MetronomeTrainerCard(store = store)
                }
            }
        } else if (isTwoPane) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(outerPad),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceLG),
                verticalAlignment = Alignment.Top,
            ) {
                Column(
                    modifier = Modifier.weight(1.05f),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    MetronomeHeroCard(store = store)
                    MetronomeBeatDotsCard(store = store)
                }
                Column(
                    modifier = Modifier.weight(0.95f),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
                ) {
                    MetronomeSignatureCard(store = store)
                    MetronomeSoundCard(store = store)
                    MetronomeTrainerCard(store = store)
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
                MetronomeHeroCard(store = store)
                MetronomeBeatDotsCard(store = store)
                MetronomeSignatureCard(store = store)
                MetronomeSoundCard(store = store)
                MetronomeTrainerCard(store = store)
            }
        }
    }
}

@Composable
fun MetronomeBookStartPane(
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
        MetronomeHeroCard(store = store)
        MetronomeBeatDotsCard(store = store)
    }
}

@Composable
fun MetronomeBookEndPane(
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
        MetronomeSignatureCard(store = store)
        MetronomeSoundCard(store = store)
        MetronomeTrainerCard(store = store)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MetronomeHeroCard(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme

    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceXL),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "${store.t("metronome", "bar", "Bar")} ${store.metroBarCount}",
                    style = MaterialTheme.typography.titleSmall,
                    fontFamily = FontFamily.Monospace,
                    color = cs.onSurfaceVariant,
                    maxLines = 1,
                    softWrap = false,
                )
                Text(
                    text = "${store.timeSigNum}/${store.timeSigDen}${if (store.compound68 && store.timeSigNum == 6) " [3+3]" else ""}",
                    style = MaterialTheme.typography.titleSmall,
                    fontFamily = FontFamily.Monospace,
                    color = extra.accentBright,
                    maxLines = 1,
                    softWrap = false,
                )
            }

            BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
                val stackSteppers = maxWidth < 252.dp
                val decButton: @Composable () -> Unit = {
                    FilledTonalIconButton(
                        onClick = {
                            store.bpm = (store.bpm - 1.0).coerceAtLeast(20.0)
                            store.syncEngine()
                        },
                        modifier = Modifier.size(TonusTokens.touchMin),
                    ) {
                        Icon(Icons.Rounded.Remove, contentDescription = "Decrease BPM")
                    }
                }
                val incButton: @Composable () -> Unit = {
                    FilledTonalIconButton(
                        onClick = {
                            store.bpm = (store.bpm + 1.0).coerceAtMost(300.0)
                            store.syncEngine()
                        },
                        modifier = Modifier.size(TonusTokens.touchMin),
                    ) {
                        Icon(Icons.Rounded.Add, contentDescription = "Increase BPM")
                    }
                }
                val bpmFont = if (stackSteppers) TonusTokens.metroBpmFont * 0.72f else TonusTokens.metroBpmFont
                val bpmReadout: @Composable (Modifier) -> Unit = { mod ->
                    Column(
                        modifier = mod.padding(horizontal = TonusTokens.spaceXS),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(
                            text = "${store.bpm.roundToInt()}",
                            fontSize = bpmFont,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                            maxLines = 1,
                            softWrap = false,
                        )
                        Text(
                            text = "BPM",
                            style = MaterialTheme.typography.labelMedium,
                            color = cs.onSurfaceVariant,
                        )
                    }
                }
                if (stackSteppers) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                    ) {
                        bpmReadout(Modifier.fillMaxWidth())
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceXL),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            decButton()
                            incButton()
                        }
                    }
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        decButton()
                        bpmReadout(Modifier.weight(1f))
                        incButton()
                    }
                }
            }

            Slider(
                value = store.bpm.toFloat(),
                onValueChange = {
                    store.bpm = it.toDouble()
                    store.syncEngine()
                },
                valueRange = 20f..300f,
                modifier = Modifier.fillMaxWidth(),
            )

            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM, Alignment.CenterHorizontally),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                Button(
                    onClick = { store.toggleMetronome() },
                    modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (store.metroRunning) extra.accentBright else cs.primary,
                        contentColor = if (store.metroRunning) extra.onAccentBright else cs.onPrimary,
                    ),
                ) {
                    Icon(if (store.metroRunning) Icons.Rounded.Stop else Icons.Rounded.PlayArrow, contentDescription = null)
                    Spacer(Modifier.width(TonusTokens.spaceXS))
                    Text(
                        text = if (store.metroRunning) store.t("metronome", "stop", "Stop") else store.t("metronome", "start", "Start"),
                        maxLines = 1,
                        softWrap = false,
                    )
                }
                OutlinedButton(
                    onClick = { store.tapTempo() },
                    modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                ) {
                    Text(store.t("metronome", "tap", "Tap"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                OutlinedButton(
                    onClick = { store.resetMetronome() },
                    modifier = Modifier.heightIn(min = TonusTokens.touchMin),
                ) {
                    Icon(Icons.Rounded.Refresh, contentDescription = null)
                    Spacer(Modifier.width(TonusTokens.spaceXS))
                    Text(store.t("metronome", "resetTimer", "Reset"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MetronomeBeatDotsCard(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val extra = LocalTonusExtraColors.current
    val cs = MaterialTheme.colorScheme
    val displayBeats = if (store.timeSigNum == 6 && store.timeSigDen == 8 && store.compound68 && store.bpmReference == TonusBpmRef.DOTTED_QUARTER) {
        2
    } else {
        store.timeSigNum
    }

    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = modifier.fillMaxWidth(),
    ) {
        // Wrap cleanly on 6/8 Eighth-Note (6 × 48dp + gaps) inside narrow phones & 2-pane columns.
        FlowRow(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceLG),
            horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
        ) {
            for (idx in 0 until displayBeats) {
                val isActive = store.metroRunning && store.metroBeatIndex == idx
                val accent = store.accents.getOrElse(idx) { 1 }
                val bg = when {
                    isActive -> extra.accentBright
                    accent == 2 -> cs.primary.copy(alpha = 0.22f)
                    else -> cs.surfaceContainerHighest
                }
                val ring = if (isActive) extra.accentBright else cs.primary.copy(alpha = if (accent == 0) 0.15f else 0.7f)
                Box(
                    modifier = Modifier
                        .size(TonusTokens.metroBeatDotSize)
                        .clip(CircleShape)
                        .background(bg)
                        .border(if (accent == 2) TonusTokens.strokeBold else TonusTokens.cardBorder, ring, CircleShape)
                        .clickable(role = Role.Button) {
                            val next = store.accents.toMutableList()
                            if (idx < next.size) {
                                next[idx] = when (accent) {
                                    2 -> 1
                                    1 -> 0
                                    else -> 2
                                }
                                store.accents = next
                                store.syncEngine()
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "${idx + 1}",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = if (isActive) extra.onAccentBright else cs.onSurface,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MetronomeSignatureCard(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(store.t("metronome", "signature", "Signature"), style = MaterialTheme.typography.titleSmall)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                listOf(2 to 4, 3 to 4, 4 to 4, 6 to 8).forEach { (n, d) ->
                    FilterChip(
                        selected = store.timeSigNum == n && store.timeSigDen == d,
                        onClick = {
                            store.timeSigNum = n
                            store.timeSigDen = d
                            store.compound68 = (n == 6 && d == 8)
                            store.accents = List(n) { i -> if (i == 0 || (n == 6 && i == 3)) 2 else 1 }
                            store.syncEngine()
                        },
                        label = { Text("$n/$d", maxLines = 1, softWrap = false) },
                    )
                }
            }

            if (store.timeSigNum == 6 && store.timeSigDen == 8) {
                Row(
                    modifier = Modifier.fillMaxWidth().heightIn(min = TonusTokens.touchMin),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = store.t("metronome", "compound68", "6/8 Compound [3+3]"),
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceSM),
                    )
                    Switch(
                        checked = store.compound68,
                        onCheckedChange = {
                            store.compound68 = it
                            store.syncEngine()
                        },
                    )
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                    verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                ) {
                    FilterChip(
                        selected = store.bpmReference == TonusBpmRef.DOTTED_QUARTER,
                        onClick = {
                            store.bpmReference = TonusBpmRef.DOTTED_QUARTER
                            store.syncEngine()
                        },
                        label = { Text(store.t("metronome", "bpmRefDottedQuarter", "Dotted Quarter"), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                    FilterChip(
                        selected = store.bpmReference == TonusBpmRef.EIGHTH,
                        onClick = {
                            store.bpmReference = TonusBpmRef.EIGHTH
                            store.syncEngine()
                        },
                        label = { Text(store.t("metronome", "bpmRefEighth", "Eighth Note"), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MetronomeSoundCard(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceMD),
        ) {
            Text(store.t("metronome", "sound", "Sound"), style = MaterialTheme.typography.titleSmall)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
                verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
            ) {
                listOf(
                    TonusMetroVoice.WOOD to store.t("metronome", "soundWood", "Wood"),
                    TonusMetroVoice.DIGITAL to store.t("metronome", "soundDigital", "Digital"),
                    TonusMetroVoice.RIM to store.t("metronome", "soundRim", "Rim"),
                ).forEach { (voice, label) ->
                    FilterChip(
                        selected = store.metroVoice == voice,
                        onClick = {
                            store.metroVoice = voice
                            store.syncEngine()
                        },
                        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
            Column {
                Text(
                    text = "${store.t("metronome", "swing", "Swing")} ${store.swingBps / 100}%",
                    style = MaterialTheme.typography.bodyMedium,
                    fontFamily = FontFamily.Monospace,
                )
                Slider(
                    value = store.swingBps.toFloat(),
                    onValueChange = {
                        store.swingBps = it.roundToInt()
                        store.syncEngine()
                    },
                    valueRange = 5000f..7500f,
                )
            }
        }
    }
}

@Composable
private fun MetronomeTrainerCard(
    store: TonusStore,
    modifier: Modifier = Modifier,
) {
    val cs = MaterialTheme.colorScheme
    OutlinedCard(
        shape = RoundedCornerShape(TonusTokens.radiusLG),
        colors = CardDefaults.outlinedCardColors(containerColor = cs.surfaceContainerLow),
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(TonusTokens.spaceXL),
            verticalArrangement = Arrangement.spacedBy(TonusTokens.spaceSM),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth().heightIn(min = TonusTokens.touchMin),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = store.t("metronome", "trainer", "BPM Ramp Trainer"),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.weight(1f).padding(end = TonusTokens.spaceSM),
                )
                Switch(
                    checked = store.trainerEnabled,
                    onCheckedChange = {
                        store.trainerEnabled = it
                        store.syncEngine()
                    },
                )
            }
            if (store.trainerEnabled) {
                Text(
                    text = "Target ${store.trainerTargetBpm.roundToInt()} BPM",
                    style = MaterialTheme.typography.bodyMedium,
                    fontFamily = FontFamily.Monospace,
                )
                Slider(
                    value = store.trainerTargetBpm.toFloat(),
                    onValueChange = {
                        store.trainerTargetBpm = it.toDouble()
                        store.syncEngine()
                    },
                    valueRange = 40f..300f,
                )
                Text(
                    text = "+${store.trainerStepBpm.roundToInt()} BPM every ${store.trainerBarsPerStep} bars",
                    style = MaterialTheme.typography.bodySmall,
                    color = cs.onSurfaceVariant,
                )
            }
        }
    }
}
