#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "tonus.h"

static void check_cond(int cond, const char *expr, int line) {
    if (!cond) {
        fprintf(stderr, "smoke_test failed at line %d: %s\n", line, expr);
        exit(1);
    }
}
#define CHECK(expr) check_cond((expr) != 0, #expr, __LINE__)

int main(void) {
    CHECK(tonus_abi_version() == TONUS_ABI_VERSION);

    TonusEngineConfig cfg = {
        .sample_rate_hz = 48000,
        .max_block_frames = 512,
        .a4_milli_hz = 440000,
        .instrument = TONUS_INSTRUMENT_GUITAR,
        .string_material = TONUS_MATERIAL_STEEL,
        .temperament = TONUS_TEMP_EQUAL,
        .route_is_speaker = 0 /* headset route: keep mic open during chime */
    };
    TonusEngine *eng = NULL;
    CHECK(tonus_engine_new(&cfg, &eng) == TONUS_OK);
    CHECK(eng != NULL);

    /* Null pointer & oversized block guards */
    CHECK(tonus_engine_process_block(NULL, NULL, 0, NULL, NULL) == TONUS_ERR_NULL_PTR);
    float dummy_mic[1024];
    TonusTunerFrame frame;
    memset(dummy_mic, 0, sizeof(dummy_mic));
    CHECK(tonus_engine_process_block(eng, dummy_mic, 1024, NULL, &frame) == TONUS_ERR_BUFFER_TOO_SMALL);

    /* Runtime config & metronome configure/transport */
    TonusRuntimeConfig rcfg = {
        .a4_milli_hz = 440000,
        .tolerance_centi_cents = 400,
        .chime_blank_ms = 900,
        .noise_gate_rms = 0.0040f,
        .manual_string_index = -1,
        .instrument = TONUS_INSTRUMENT_GUITAR,
        .string_material = TONUS_MATERIAL_STEEL,
        .temperament = TONUS_TEMP_EQUAL,
        .accidental_pref = TONUS_ACC_AUTO,
        .sound_enabled = 1,
        .route_is_speaker = 0,
        .num_strings = 6,
        .string_midis = {40, 45, 50, 55, 59, 64}
    };
    CHECK(tonus_engine_set_config(eng, &rcfg) == TONUS_OK);
    TonusMetroConfig mcfg = {
        .bpm_milli = 100000,
        .time_sig_num = 4,
        .time_sig_den = 4,
        .subdivision = 1,
        .swing_bps = 5000,
        .accents = {2, 1, 1, 1},
        .trainer_bars_per_step = 4,
        .trainer_target_bpm_milli = 140000,
        .trainer_step_bpm_milli = 2000
    };
    CHECK(tonus_metro_configure(eng, &mcfg) == TONUS_OK);
    CHECK(tonus_engine_trigger_chuck(eng) == TONUS_OK);
    CHECK(tonus_engine_load_sample_bank(eng, NULL, 0, 0) == TONUS_ERR_NULL_PTR);
    const int32_t chord_g[6] = {43, 47, 50, 55, 59, 67};
    CHECK(tonus_engine_trigger_chord(eng, chord_g, 6, 0, 0.85f, 18.0f, 0, 1) == TONUS_OK);
    CHECK(tonus_engine_stop_strings(eng, 20.0f) == TONUS_OK);

    /* Spell note in Eb Standard */
    TonusSpellContext sctx = { .key_signature_fifths = 0, .accidental_pref = TONUS_ACC_AUTO, .tuning_is_flat = 1 };
    char note_buf[16];
    CHECK(tonus_theory_spell_note(49, &sctx, note_buf, sizeof(note_buf)) == TONUS_OK);
    CHECK(strcmp(note_buf, "Db") == 0);

    /* Solve C major chord */
    TonusChordQuery cq = {
        .root_pc = 0, .quality = 0, .capo_fret = 0, .max_stretch = 4, .num_strings = 6,
        .open_midis = {40, 45, 50, 55, 59, 64, 0, 0}
    };
    TonusChordVoicing voicings[4];
    size_t count = 0;
    CHECK(tonus_theory_solve_chords(&cq, voicings, 4, &count) == TONUS_OK);
    CHECK(count > 0);

    /* Query chord library & pattern library & progressions JSON */
    TonusLibraryChord lib_chords[8];
    size_t lib_count = 0;
    CHECK(tonus_theory_query_chords(0, 9, 1, -1, lib_chords, 8, &lib_count) == TONUS_OK);
    CHECK(lib_count >= 2);
    CHECK(lib_chords[0].fingers[2] == 2 && lib_chords[0].fingers[3] == 3);
    CHECK(tonus_theory_pattern_count() == 62);
    TonusPatternInfo pinfo;
    CHECK(tonus_theory_get_pattern(1, &pinfo) == TONUS_OK);
    CHECK(strcmp(pinfo.id, "strum-folk-island") == 0);
    CHECK(pinfo.difficulty == 1 && strcmp(pinfo.title, "Island Strum") == 0);
    char *prog_json = NULL;
    size_t prog_len = 0;
    CHECK(tonus_theory_progression_json(&prog_json, &prog_len) == TONUS_OK);
    CHECK(prog_json != NULL && prog_len > 100);
    tonus_string_free(prog_json, prog_len);
    CHECK(tonus_engine_trigger_string_pluck(eng, 64, 5, 0.8f, 0) == TONUS_OK);
    TonusTrainerConfig tcfg;
    memset(&tcfg, 0, sizeof(tcfg));
    tcfg.mode = 1;
    tcfg.pattern_index = 1;
    tcfg.chord_count = 1;
    tcfg.beats_per_chord = 4;
    tcfg.speed_pct = 100;
    tcfg.click_mix = 1;
    tcfg.base_bpm_milli = 96000;
    tcfg.ramp_bars_per_step = 4;
    tcfg.ramp_target_bpm_milli = 120000;
    tcfg.ramp_step_bpm_milli = 4000;
    tcfg.swing_bps = 5000;
    tcfg.slots[0].num_strings = 6;
    const int32_t gstd[6] = {40, 45, 50, 55, 59, 64};
    const int8_t c_frets[6] = {-1, 3, 2, 0, 1, 0};
    memcpy(tcfg.slots[0].open_midis, gstd, sizeof(gstd));
    memcpy(tcfg.slots[0].frets, c_frets, sizeof(c_frets));
    tcfg.slots[0].primary_bass_string = 1;
    tcfg.slots[0].alt_bass_string = 0;
    tcfg.slots[0].lowest_bass_string = 1;
    CHECK(tonus_trainer_configure(eng, &tcfg) == TONUS_OK);
    CHECK(tonus_trainer_transport(eng, 0) == TONUS_OK);
    TonusTrainerFrame tframe;
    CHECK(tonus_trainer_get_frame(eng, &tframe) == TONUS_OK);
    CHECK(tframe.playing == 1);
    CHECK(tonus_trainer_transport(eng, 1) == TONUS_OK);

    /* Store migration fail-closed on future schema_version = 2 */
    char *out_json = NULL;
    size_t out_len = 0;
    CHECK(tonus_store_migrate_json("{\"schema_version\":2}", &out_json, &out_len) == TONUS_ERR_SCHEMA_UNSUPPORTED);
    CHECK(tonus_store_migrate_json("{\"tuner_lang_v1\":\"en\"}", &out_json, &out_len) == TONUS_OK);
    CHECK(out_json != NULL && out_len > 0);
    tonus_string_free(out_json, out_len);

    /* Process 80 blocks of 512 frames (within max_block_frames=512) of 110 Hz A2 */
    float mic[512];
    float synth[512];
    double ph = 0.0;
    CHECK(tonus_engine_trigger_pluck(eng, 45, 0) == TONUS_OK);
    CHECK(tonus_metro_transport(eng, TONUS_METRO_START) == TONUS_OK);
    for (int b = 0; b < 80; ++b) {
        for (int i = 0; i < 512; ++i) {
            mic[i] = (float)(0.3 * sin(2.0 * 3.141592653589793 * ph) + 0.2 * sin(4.0 * 3.141592653589793 * ph));
            ph += 110.0 / 48000.0;
        }
        CHECK(tonus_engine_process_block(eng, mic, 512, b % 2 == 0 ? synth : NULL, &frame) == TONUS_OK);
    }
    CHECK(frame.frequency_hz > 109.0f && frame.frequency_hz < 111.0f);

    tonus_engine_free(eng);
    printf("tonus C17 smoke test OK (detected=%.3f Hz, chords=%zu)\n", frame.frequency_hz, count);
    return 0;
}
