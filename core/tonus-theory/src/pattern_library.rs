//! Right-Hand Strumming & Fingerpicking Pattern Library (`62` patterns: `36` Strumming + `26`
//! Fingerpicking) with dynamic `VoiceRole` string resolution so every pattern plays musically
//! cleanly on 6-string Guitar and 4-string Ukulele (High-G & Low-G).

use crate::chord_library::{LibraryVoicing, MAX_LIB_STRINGS};

pub const MAX_PATTERN_STEPS: usize = 32;
pub const MAX_STEP_ROLES: usize = 4;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternCategory {
    Strum = 0,
    Fingerpick = 1,
    Groove = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternGenre {
    Essential = 0,
    Pop = 1,
    Rock = 2,
    Folk = 3,
    Groove = 4,
    LatinJazz = 5,
    Classical = 6,
    Ukulele = 7,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepAction {
    Rest = 0,      // '-'
    Tie = 1,       // '~'
    StrumDown = 2, // 'D'
    StrumUp = 3,   // 'U'
    Chuck = 4,     // 'X'
    Pluck = 5,     // single finger or simultaneous pinch (1..=4 roles)
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StringTarget {
    AllStrings = 0,
    BassOnly = 1,
    TrebleOnly = 2,
    ExplicitRoles = 3,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceRole {
    None = 0,
    BassRoot = 1,
    BassAlt = 2,
    BassLowest = 3,
    High1 = 4,
    High2 = 5,
    High3 = 6,
    High4 = 7,
    Mid = 8,
}

pub const FINGER_P: u8 = 0x01;
pub const FINGER_I: u8 = 0x02;
pub const FINGER_M: u8 = 0x04;
pub const FINGER_A: u8 = 0x08;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternStep {
    pub action: StepAction,
    pub accent: u8, // 0=soft/ghost, 1=normal, 2=accent (>), 3=macro_secondary
    pub finger_mask: u8,
    pub target_mode: StringTarget,
    pub role_count: u8,
    pub roles: [VoiceRole; MAX_STEP_ROLES],
}

#[derive(Clone, Copy, Debug)]
pub struct RhythmPatternDef {
    pub id: &'static str,
    pub title: &'static str,
    pub category: PatternCategory,
    pub genre: PatternGenre,
    pub difficulty: u8,      // 1=Beginner, 2=Intermediate, 3=Advanced
    pub instrument_hint: u8, // 0=all, 1=guitar_first, 2=ukulele_first
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub compound_6_8: bool,
    pub bpm_ref: u8,     // 0=quarter, 1=dotted_quarter
    pub subdivision: u8, // 2=8ths, 3=triplet_or_compound, 4=16ths
    pub default_bpm: u16,
    pub swing_bps: u16,
    pub step_count: u8,
    pub steps: &'static [PatternStep],
}

const NO_ROLES: [VoiceRole; MAX_STEP_ROLES] = [VoiceRole::None; MAX_STEP_ROLES];

const fn rest() -> PatternStep {
    PatternStep { action: StepAction::Rest, accent: 0, finger_mask: 0, target_mode: StringTarget::AllStrings, role_count: 0, roles: NO_ROLES }
}
const fn tie() -> PatternStep {
    PatternStep { action: StepAction::Tie, accent: 0, finger_mask: 0, target_mode: StringTarget::AllStrings, role_count: 0, roles: NO_ROLES }
}
const fn strum_d(accent: u8, target: StringTarget) -> PatternStep {
    PatternStep { action: StepAction::StrumDown, accent, finger_mask: 0, target_mode: target, role_count: 0, roles: NO_ROLES }
}
const fn strum_u(accent: u8, target: StringTarget) -> PatternStep {
    PatternStep { action: StepAction::StrumUp, accent, finger_mask: 0, target_mode: target, role_count: 0, roles: NO_ROLES }
}
const fn chuck(accent: u8) -> PatternStep {
    PatternStep { action: StepAction::Chuck, accent, finger_mask: 0, target_mode: StringTarget::AllStrings, role_count: 0, roles: NO_ROLES }
}
const fn pluck1(accent: u8, finger: u8, r0: VoiceRole) -> PatternStep {
    PatternStep {
        action: StepAction::Pluck,
        accent,
        finger_mask: finger,
        target_mode: StringTarget::ExplicitRoles,
        role_count: 1,
        roles: [r0, VoiceRole::None, VoiceRole::None, VoiceRole::None],
    }
}
const fn pluck2(accent: u8, fingers: u8, r0: VoiceRole, r1: VoiceRole) -> PatternStep {
    PatternStep {
        action: StepAction::Pluck,
        accent,
        finger_mask: fingers,
        target_mode: StringTarget::ExplicitRoles,
        role_count: 2,
        roles: [r0, r1, VoiceRole::None, VoiceRole::None],
    }
}
const fn pluck3(accent: u8, fingers: u8, r0: VoiceRole, r1: VoiceRole, r2: VoiceRole) -> PatternStep {
    PatternStep {
        action: StepAction::Pluck,
        accent,
        finger_mask: fingers,
        target_mode: StringTarget::ExplicitRoles,
        role_count: 3,
        roles: [r0, r1, r2, VoiceRole::None],
    }
}
const fn pluck4(accent: u8, fingers: u8, r0: VoiceRole, r1: VoiceRole, r2: VoiceRole, r3: VoiceRole) -> PatternStep {
    PatternStep {
        action: StepAction::Pluck,
        accent,
        finger_mask: fingers,
        target_mode: StringTarget::ExplicitRoles,
        role_count: 4,
        roles: [r0, r1, r2, r3],
    }
}

use StringTarget::{AllStrings as All, BassOnly as Bass, TrebleOnly as Treb};
use VoiceRole::{BassAlt as BAlt, BassLowest as BLow, BassRoot as BRoot, High1 as H1, High2 as H2, High3 as H3, High4 as H4, Mid};

// ---------------------------------------------------------------------------
// Existing 12 Strumming Step Sequences (indices 0..11 preserved verbatim)
// ---------------------------------------------------------------------------
static S_FOLK_BASIC: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(1, All), tie(),
    strum_d(2, All), strum_u(0, All), strum_d(1, All), strum_u(0, All),
];
static S_FOLK_ISLAND: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(1, All), strum_u(1, All),
    tie(), strum_u(2, All), strum_d(1, All), strum_u(0, All),
];
static S_UKE_ISLAND_CHUCK: &[PatternStep] = &[
    strum_d(2, All), tie(), chuck(2), strum_u(1, All),
    tie(), strum_u(1, All), chuck(2), strum_u(0, All),
];
static S_POP_8: &[PatternStep] = &[
    strum_d(2, All), strum_u(0, All), chuck(2), strum_u(1, All),
    strum_d(1, All), strum_u(0, All), chuck(2), strum_u(1, All),
];
static S_POP_DRIVING: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(1, All), strum_u(1, All),
    strum_d(2, All), strum_u(0, All), strum_d(1, All), strum_u(0, All),
];
static S_BALLAD_44: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(0, Treb), strum_u(0, Treb),
    tie(), strum_u(0, Treb), strum_d(0, Treb), strum_u(0, Treb),
];
static S_ROCK_DRIVE: &[PatternStep] = &[
    strum_d(2, All), strum_d(1, All), strum_d(1, All), strum_u(1, All),
    strum_d(2, All), strum_d(1, All), strum_d(1, All), strum_u(1, All),
];
static S_FUNK_16: &[PatternStep] = &[
    strum_d(2, All), chuck(0), strum_u(1, Treb), strum_d(1, Treb),
    chuck(1), strum_u(1, Treb), tie(), strum_u(0, Treb),
    strum_d(2, All), chuck(0), strum_u(1, Treb), strum_d(1, Treb),
    chuck(1), rest(), strum_d(1, All), strum_u(0, Treb),
];
static S_REGGAE_SKANK: &[PatternStep] = &[
    rest(), strum_u(2, Treb), chuck(1), strum_u(1, Treb),
    rest(), strum_u(2, Treb), chuck(1), strum_u(1, Treb),
];
static S_WALTZ_34: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(1, Treb), strum_u(0, Treb),
    strum_d(1, Treb), strum_u(0, Treb),
];
static S_BALLAD_68: &[PatternStep] = &[
    strum_d(2, Bass), strum_d(0, Treb), strum_u(0, Treb),
    strum_d(3, Treb), strum_d(0, Treb), strum_u(0, Treb),
];
static S_BLUES_SHUFFLE: &[PatternStep] = &[
    strum_d(2, Bass), strum_u(0, Treb), chuck(2), strum_u(0, Treb),
    strum_d(2, Bass), strum_u(0, Treb), chuck(2), strum_u(0, Treb),
];

// ---------------------------------------------------------------------------
// Existing 8 Fingerpicking Step Sequences (indices 12..19 preserved verbatim)
// ---------------------------------------------------------------------------
static P_CLASSICAL_PIMA: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2), pluck1(2, FINGER_A, H1),
    pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3),
];
static P_POP_ARPEGGIO: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3),
    pluck1(2, FINGER_A, H1), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3),
];
static P_TRAVIS: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_M, BRoot, H2), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_A, H1),
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_M, H2),
];
static P_FOLK_ALT_BASS: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_M, H2),
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_A, H1),
];
static P_68_BALLAD: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2),
    pluck1(3, FINGER_A, H1), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3),
];
static P_WALTZ_34: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), tie(),
    pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2),
    pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H2),
];
static P_BOSSA: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot),
    pluck2(1, FINGER_I | FINGER_M, H3, H2),
    rest(),
    pluck3(2, FINGER_I | FINGER_M | FINGER_A, H3, H2, H1),
    pluck1(1, FINGER_P, BAlt),
    rest(),
    pluck2(1, FINGER_I | FINGER_M, H3, H2),
    rest(),
];
static P_UKE_CIMA: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2), pluck1(2, FINGER_A, H1),
    pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H2),
];

// ---------------------------------------------------------------------------
// 24 New Strumming Step Sequences (indices 20..43)
// ---------------------------------------------------------------------------
static S_WHOLE_DOWN: &[PatternStep] = &[
    strum_d(2, All), tie(), tie(), tie(),
    strum_d(1, All), tie(), tie(), tie(),
];
static S_QUARTER_DOWN: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(1, All), tie(),
    strum_d(1, All), tie(), strum_d(1, All), tie(),
];
static S_COUNTRY_BOOM_CHICK: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(1, Treb), strum_u(0, Treb),
    strum_d(1, Bass), tie(), strum_d(1, Treb), strum_u(0, Treb),
];
static S_POP_16TH_GROOVE: &[PatternStep] = &[
    strum_d(2, All), tie(), tie(), tie(),
    strum_d(1, All), tie(), strum_u(0, Treb), tie(),
    tie(), tie(), strum_u(2, Treb), tie(),
    strum_d(1, All), strum_u(0, Treb), strum_d(1, All), strum_u(0, Treb),
];
static S_POP_PALM_BALLAD: &[PatternStep] = &[
    strum_d(2, Bass), strum_d(0, Bass), chuck(2), strum_u(0, Treb),
    strum_d(1, Bass), strum_d(0, Bass), chuck(2), strum_u(0, Treb),
];
static S_POP_SLAP_STRUM: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(0, Treb), strum_u(0, Treb),
    chuck(2), rest(), strum_d(0, Treb), strum_u(0, Treb),
    tie(), tie(), strum_u(1, Treb), strum_d(0, Treb),
    chuck(2), rest(), strum_d(0, Treb), strum_u(0, Treb),
];
static S_ROCK_POWER_CHUG: &[PatternStep] = &[
    strum_d(2, Bass), strum_d(0, Bass), chuck(2), strum_d(0, Bass),
    strum_d(2, Bass), strum_d(0, Bass), chuck(2), strum_d(1, Treb),
];
static S_INDIE_JANGLE_16: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(0, Treb), strum_u(1, Treb),
    strum_d(1, All), tie(), strum_d(0, Treb), strum_u(1, Treb),
    strum_d(2, All), strum_u(0, Treb), tie(), strum_u(1, Treb),
    strum_d(1, All), strum_u(0, Treb), strum_d(0, Treb), strum_u(1, Treb),
];
static S_128_BOOGIE: &[PatternStep] = &[
    strum_d(2, Bass), strum_d(0, Bass), strum_u(0, Treb),
    strum_d(1, Treb), strum_d(0, Bass), strum_u(0, Treb),
    strum_d(3, Bass), strum_d(0, Bass), strum_u(0, Treb),
    chuck(2), strum_d(0, Treb), strum_u(0, Treb),
];
static S_CARTER_SCRATCH: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(1, Treb), strum_u(0, Treb),
    strum_d(1, Bass), strum_u(0, Treb), strum_d(1, Treb), strum_u(0, Treb),
];
static S_COUNTRY_TRAIN: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(0, Treb), strum_u(0, Treb),
    chuck(2), rest(), strum_d(0, Treb), strum_u(1, Treb),
    strum_d(2, Bass), tie(), strum_d(0, Treb), strum_u(0, Treb),
    chuck(2), rest(), strum_d(0, Treb), strum_u(1, Treb),
];
static S_COUNTRY_WALTZ: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(1, Treb), tie(),
    strum_d(1, Treb), strum_u(0, Treb),
];
static S_BLUEGRASS_BOOM: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(1, Treb), strum_u(0, Treb),
];
static S_SKA_UPSTROKE: &[PatternStep] = &[
    rest(), strum_u(2, Treb), rest(), strum_u(2, Treb),
    rest(), strum_u(2, Treb), rest(), strum_u(2, Treb),
];
static S_NEOSOUL_POCKET: &[PatternStep] = &[
    strum_d(2, Bass), tie(), rest(), strum_u(0, Treb),
    chuck(2), rest(), strum_d(0, Treb), strum_u(0, Treb),
    rest(), strum_u(1, Treb), strum_d(0, Bass), rest(),
    chuck(2), rest(), strum_d(0, Treb), strum_u(0, Treb),
];
static S_MOTOWN_BACKBEAT: &[PatternStep] = &[
    strum_d(2, Bass), tie(), chuck(2), strum_u(0, Treb),
    tie(), strum_u(1, Treb), chuck(2), strum_u(0, Treb),
];
static S_CALYPSO_GROOVE: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(1, All), strum_u(2, Treb),
    tie(), strum_u(1, Treb), strum_d(1, All), strum_u(0, Treb),
];
static S_BOSSA_COMP: &[PatternStep] = &[
    strum_d(2, Bass), strum_d(0, Treb), rest(), strum_u(2, Treb),
    strum_d(1, Bass), rest(), strum_d(1, Treb), rest(),
];
static S_RUMBA_FLAMENCA: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(0, Treb), strum_u(1, Treb),
    tie(), strum_u(1, Treb), strum_d(0, Treb), strum_u(0, Treb),
    chuck(2), rest(), strum_d(1, Treb), strum_u(0, Treb),
    tie(), strum_u(1, Treb), strum_d(0, Treb), strum_u(0, Treb),
];
static S_FREDDIE_GREEN: &[PatternStep] = &[
    strum_d(2, Bass), rest(), strum_d(1, Treb), rest(),
    strum_d(2, Bass), rest(), strum_d(1, Treb), rest(),
];
static S_BOLERO_LATIN: &[PatternStep] = &[
    strum_d(2, Bass), tie(), strum_d(0, Treb), strum_u(0, Treb),
    strum_d(2, Treb), tie(), strum_d(1, Treb), tie(),
];
static S_UKE_HAWAIIAN: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(0, Treb), strum_u(2, All),
    tie(), strum_u(1, All), strum_d(0, Treb), strum_u(0, All),
];
static S_UKE_TRIPLET_ROLL: &[PatternStep] = &[
    strum_d(2, All), strum_u(0, Treb), strum_d(0, Treb),
    strum_d(1, All), strum_u(0, Treb), strum_d(0, Treb),
    strum_d(2, All), strum_u(0, Treb), strum_d(0, Treb),
    strum_d(1, All), strum_u(0, Treb), strum_d(0, Treb),
];
static S_UKE_FORMBY_SPLIT: &[PatternStep] = &[
    strum_d(2, All), tie(), strum_d(0, Treb), strum_u(1, All),
    strum_d(2, Treb), strum_u(0, Treb), strum_d(0, All), strum_u(1, Treb),
];

// ---------------------------------------------------------------------------
// 18 New Fingerpicking Step Sequences (indices 44..61)
// ---------------------------------------------------------------------------
static P_GIULIANI_1: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3), pluck1(1, FINGER_M, H2), pluck1(0, FINGER_I, H3),
    pluck1(2, FINGER_P, BAlt), pluck1(0, FINGER_I, H3), pluck1(1, FINGER_M, H2), pluck1(0, FINGER_I, H3),
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3), pluck1(1, FINGER_M, H2), pluck1(0, FINGER_I, H3),
    pluck1(2, FINGER_P, BAlt), pluck1(0, FINGER_I, H3), pluck1(1, FINGER_M, H2), pluck1(0, FINGER_I, H3),
];
static P_GIULIANI_2: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck2(1, FINGER_I | FINGER_M, H3, H2),
    pluck1(1, FINGER_P, BAlt), pluck2(1, FINGER_M | FINGER_A, H2, H1),
    pluck1(2, FINGER_P, BRoot), pluck2(1, FINGER_I | FINGER_M, H3, H2),
    pluck1(1, FINGER_P, BAlt), pluck2(1, FINGER_M | FINGER_A, H2, H1),
];
static P_CARCASSI_68: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_A, BRoot, H1), pluck1(0, FINGER_I, H3), pluck1(0, FINGER_M, H2),
    pluck1(3, FINGER_P, BAlt), pluck1(0, FINGER_I, H3), pluck1(1, FINGER_M, H2),
];
static P_TREMOLO_PREP: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H1), pluck1(0, FINGER_I, H1),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H1), pluck1(0, FINGER_I, H1),
    pluck1(2, FINGER_P, BRoot), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H1), pluck1(0, FINGER_I, H1),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H1), pluck1(0, FINGER_I, H1),
];
static P_DUST_IN_WIND: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_A, BRoot, H1), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_M, H2),
    pluck1(2, FINGER_P, BRoot), pluck1(1, FINGER_A, H1),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_I, H3),
];
static P_TRAVIS_INSIDE_OUT: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_M, H2),
    pluck1(2, FINGER_P, BRoot), pluck1(1, FINGER_A, H1),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_I, H3),
];
static P_CARTER_MELODY: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck2(1, FINGER_M | FINGER_A, H2, H1),
    pluck1(2, FINGER_P, BLow), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_M, H2),
];
static P_BUM_DITTY: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), rest(),
    pluck3(1, FINGER_I | FINGER_M | FINGER_A, H3, H2, H1), rest(),
    pluck1(2, FINGER_P, BAlt), rest(),
    pluck2(1, FINGER_I | FINGER_M, H3, H2), rest(),
];
static P_SLAP_FINGERSTYLE: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_A, BRoot, H1), pluck1(0, FINGER_I, H3),
    chuck(2), pluck1(0, FINGER_M, H2),
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    chuck(2), pluck1(1, FINGER_M, H2),
];
static P_PINCH_BLOCK: &[PatternStep] = &[
    pluck4(2, FINGER_P | FINGER_I | FINGER_M | FINGER_A, BRoot, H3, H2, H1), rest(),
    pluck3(1, FINGER_I | FINGER_M | FINGER_A, H3, H2, H1), rest(),
    pluck1(2, FINGER_P, BAlt), rest(),
    pluck3(1, FINGER_I | FINGER_M | FINGER_A, H3, H2, H1), rest(),
];
static P_WATERFALL_DESC: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_A, H1), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3),
];
static P_BROKEN_TRIADS: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3), pluck2(1, FINGER_P | FINGER_A, BAlt, H1),
    pluck1(0, FINGER_M, H2), pluck1(0, FINGER_I, H3), pluck1(1, FINGER_P, Mid), pluck1(0, FINGER_M, H2),
];
static P_DELTA_BLUES: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck2(1, FINGER_P | FINGER_A, BRoot, H1),
    pluck1(1, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
    pluck1(2, FINGER_P, BRoot), pluck2(1, FINGER_P | FINGER_M, BRoot, H2),
    pluck1(1, FINGER_P, BRoot), pluck1(0, FINGER_I, H3),
];
static P_PIEDMONT_RAG: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_A, BRoot, H1), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_M, H2),
    pluck2(2, FINGER_P | FINGER_A, BRoot, H1), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_M, H2),
];
static P_WALKING_JAZZ: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck3(1, FINGER_I | FINGER_M | FINGER_A, H3, H2, H1),
    pluck1(1, FINGER_P, BAlt), rest(),
    pluck1(2, FINGER_P, BLow), pluck3(1, FINGER_I | FINGER_M | FINGER_A, H3, H2, H1),
    pluck1(1, FINGER_P, BAlt), pluck2(0, FINGER_I | FINGER_M, H3, H2),
];
static P_UKE_ISLAND_ARP: &[PatternStep] = &[
    pluck1(2, FINGER_P, BRoot), pluck1(0, FINGER_I, H4), pluck1(1, FINGER_M, H2), pluck1(0, FINGER_I, H4),
    pluck1(2, FINGER_A, H1), pluck1(0, FINGER_I, H4), pluck1(1, FINGER_M, H2), pluck1(0, FINGER_I, H4),
];
static P_UKE_HAWAIIAN_WALTZ: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_A, BRoot, H1), pluck1(0, FINGER_I, H4),
    pluck1(1, FINGER_M, H2), pluck1(0, FINGER_A, H1),
    pluck1(1, FINGER_I, H4), pluck1(0, FINGER_M, H2),
];
static P_UKE_LOWG_TRAVIS: &[PatternStep] = &[
    pluck2(2, FINGER_P | FINGER_M, BLow, H2), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(1, FINGER_A, H1),
    pluck1(2, FINGER_P, BLow), pluck1(0, FINGER_I, H3),
    pluck1(1, FINGER_P, BAlt), pluck1(0, FINGER_M, H2),
];

pub const PATTERN_LIBRARY: &[RhythmPatternDef] = &[
    // --- Existing 0..19 (IDs & order 100% preserved) ---
    RhythmPatternDef { id: "strum-folk-basic", title: "Steady 8ths (Basic)", category: PatternCategory::Strum, genre: PatternGenre::Essential, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 84, swing_bps: 5000, step_count: 8, steps: S_FOLK_BASIC },
    RhythmPatternDef { id: "strum-folk-island", title: "Island Strum", category: PatternCategory::Strum, genre: PatternGenre::Essential, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 96, swing_bps: 5000, step_count: 8, steps: S_FOLK_ISLAND },
    RhythmPatternDef { id: "strum-uke-island-chuck", title: "Chunk-Up Island", category: PatternCategory::Strum, genre: PatternGenre::Ukulele, difficulty: 2, instrument_hint: 2, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 100, swing_bps: 5000, step_count: 8, steps: S_UKE_ISLAND_CHUCK },
    RhythmPatternDef { id: "strum-pop-8", title: "Pop 8th Chuck", category: PatternCategory::Strum, genre: PatternGenre::Pop, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 104, swing_bps: 5000, step_count: 8, steps: S_POP_8 },
    RhythmPatternDef { id: "strum-pop-driving", title: "Pop Driving 8ths", category: PatternCategory::Strum, genre: PatternGenre::Pop, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 108, swing_bps: 5000, step_count: 8, steps: S_POP_DRIVING },
    RhythmPatternDef { id: "strum-ballad-44", title: "4/4 Pop Ballad", category: PatternCategory::Strum, genre: PatternGenre::Pop, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 72, swing_bps: 5000, step_count: 8, steps: S_BALLAD_44 },
    RhythmPatternDef { id: "strum-rock-drive", title: "Classic Rock Drive", category: PatternCategory::Strum, genre: PatternGenre::Rock, difficulty: 1, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 118, swing_bps: 5000, step_count: 8, steps: S_ROCK_DRIVE },
    RhythmPatternDef { id: "strum-funk-16", title: "16th Funk Scratch", category: PatternCategory::Strum, genre: PatternGenre::Groove, difficulty: 3, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 92, swing_bps: 5000, step_count: 16, steps: S_FUNK_16 },
    RhythmPatternDef { id: "strum-reggae-skank", title: "Reggae One-Drop Skank", category: PatternCategory::Strum, genre: PatternGenre::Groove, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 86, swing_bps: 5000, step_count: 8, steps: S_REGGAE_SKANK },
    RhythmPatternDef { id: "strum-waltz-34", title: "3/4 Waltz", category: PatternCategory::Strum, genre: PatternGenre::Essential, difficulty: 1, instrument_hint: 0, time_sig_num: 3, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 112, swing_bps: 5000, step_count: 6, steps: S_WALTZ_34 },
    RhythmPatternDef { id: "strum-ballad-68", title: "6/8 Folk Ballad", category: PatternCategory::Strum, genre: PatternGenre::Folk, difficulty: 1, instrument_hint: 0, time_sig_num: 6, time_sig_den: 8, compound_6_8: true, bpm_ref: 1, subdivision: 3, default_bpm: 54, swing_bps: 5000, step_count: 6, steps: S_BALLAD_68 },
    RhythmPatternDef { id: "strum-blues-shuffle", title: "Blues Shuffle", category: PatternCategory::Strum, genre: PatternGenre::Rock, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 100, swing_bps: 6600, step_count: 8, steps: S_BLUES_SHUFFLE },
    RhythmPatternDef { id: "pick-classical-pima", title: "Classical p-i-m-a", category: PatternCategory::Fingerpick, genre: PatternGenre::Classical, difficulty: 1, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 80, swing_bps: 5000, step_count: 8, steps: P_CLASSICAL_PIMA },
    RhythmPatternDef { id: "pick-pop-arpeggio", title: "4/4 Pop Arpeggio", category: PatternCategory::Fingerpick, genre: PatternGenre::Pop, difficulty: 1, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 82, swing_bps: 5000, step_count: 8, steps: P_POP_ARPEGGIO },
    RhythmPatternDef { id: "pick-travis", title: "Classic Travis Picking", category: PatternCategory::Fingerpick, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 92, swing_bps: 5000, step_count: 8, steps: P_TRAVIS },
    RhythmPatternDef { id: "pick-folk-alt-bass", title: "Alternating-Bass Folk", category: PatternCategory::Fingerpick, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 88, swing_bps: 5000, step_count: 8, steps: P_FOLK_ALT_BASS },
    RhythmPatternDef { id: "pick-68-ballad", title: "6/8 Slow Ballad", category: PatternCategory::Fingerpick, genre: PatternGenre::Pop, difficulty: 1, instrument_hint: 0, time_sig_num: 6, time_sig_den: 8, compound_6_8: true, bpm_ref: 1, subdivision: 3, default_bpm: 58, swing_bps: 5000, step_count: 6, steps: P_68_BALLAD },
    RhythmPatternDef { id: "pick-waltz-34", title: "3/4 Waltz Arpeggio", category: PatternCategory::Fingerpick, genre: PatternGenre::Classical, difficulty: 1, instrument_hint: 0, time_sig_num: 3, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 108, swing_bps: 5000, step_count: 6, steps: P_WALTZ_34 },
    RhythmPatternDef { id: "pick-bossa", title: "João Gilberto Bossa", category: PatternCategory::Fingerpick, genre: PatternGenre::LatinJazz, difficulty: 3, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 112, swing_bps: 5000, step_count: 8, steps: P_BOSSA },
    RhythmPatternDef { id: "pick-uke-cima", title: "Campanella T-I-M-A Roll", category: PatternCategory::Fingerpick, genre: PatternGenre::Ukulele, difficulty: 2, instrument_hint: 2, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 96, swing_bps: 5000, step_count: 8, steps: P_UKE_CIMA },

    // --- 24 New Strumming Patterns (indices 20..43) ---
    RhythmPatternDef { id: "strum-whole-down", title: "Half-Note Downstrokes", category: PatternCategory::Strum, genre: PatternGenre::Essential, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 72, swing_bps: 5000, step_count: 8, steps: S_WHOLE_DOWN },
    RhythmPatternDef { id: "strum-quarter-down", title: "Quarter Downstrokes", category: PatternCategory::Strum, genre: PatternGenre::Essential, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 92, swing_bps: 5000, step_count: 8, steps: S_QUARTER_DOWN },
    RhythmPatternDef { id: "strum-country-boom-chick", title: "Country Boom-Chick", category: PatternCategory::Strum, genre: PatternGenre::Essential, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 104, swing_bps: 5000, step_count: 8, steps: S_COUNTRY_BOOM_CHICK },
    RhythmPatternDef { id: "strum-pop-16th-groove", title: "Modern Pop 16th Groove", category: PatternCategory::Strum, genre: PatternGenre::Pop, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 84, swing_bps: 5000, step_count: 16, steps: S_POP_16TH_GROOVE },
    RhythmPatternDef { id: "strum-pop-palm-ballad", title: "Pop Palm-Mute Ballad", category: PatternCategory::Strum, genre: PatternGenre::Pop, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 78, swing_bps: 5000, step_count: 8, steps: S_POP_PALM_BALLAD },
    RhythmPatternDef { id: "strum-pop-slap-strum", title: "Percussive Slap-Strum", category: PatternCategory::Strum, genre: PatternGenre::Pop, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 88, swing_bps: 5000, step_count: 16, steps: S_POP_SLAP_STRUM },
    RhythmPatternDef { id: "strum-rock-power-chug", title: "Power-Chord Chug", category: PatternCategory::Strum, genre: PatternGenre::Rock, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 124, swing_bps: 5000, step_count: 8, steps: S_ROCK_POWER_CHUG },
    RhythmPatternDef { id: "strum-indie-jangle-16", title: "Indie Jangle 16ths", category: PatternCategory::Strum, genre: PatternGenre::Rock, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 96, swing_bps: 5000, step_count: 16, steps: S_INDIE_JANGLE_16 },
    RhythmPatternDef { id: "strum-128-boogie", title: "12/8 Shuffle Boogie", category: PatternCategory::Strum, genre: PatternGenre::Rock, difficulty: 2, instrument_hint: 1, time_sig_num: 12, time_sig_den: 8, compound_6_8: true, bpm_ref: 1, subdivision: 3, default_bpm: 82, swing_bps: 5000, step_count: 12, steps: S_128_BOOGIE },
    RhythmPatternDef { id: "strum-carter-scratch", title: "Carter Scratch", category: PatternCategory::Strum, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 106, swing_bps: 5000, step_count: 8, steps: S_CARTER_SCRATCH },
    RhythmPatternDef { id: "strum-country-train", title: "Country Train Beat", category: PatternCategory::Strum, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 104, swing_bps: 5000, step_count: 16, steps: S_COUNTRY_TRAIN },
    RhythmPatternDef { id: "strum-country-waltz", title: "Country Waltz 3/4", category: PatternCategory::Strum, genre: PatternGenre::Folk, difficulty: 1, instrument_hint: 0, time_sig_num: 3, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 108, swing_bps: 5000, step_count: 6, steps: S_COUNTRY_WALTZ },
    RhythmPatternDef { id: "strum-bluegrass-boom", title: "Bluegrass Boom-Chucka", category: PatternCategory::Strum, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 2, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 116, swing_bps: 5000, step_count: 4, steps: S_BLUEGRASS_BOOM },
    RhythmPatternDef { id: "strum-ska-upstroke", title: "Ska Upstroke Chop", category: PatternCategory::Strum, genre: PatternGenre::Groove, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 132, swing_bps: 5000, step_count: 8, steps: S_SKA_UPSTROKE },
    RhythmPatternDef { id: "strum-neosoul-pocket", title: "Neo-Soul Pocket", category: PatternCategory::Strum, genre: PatternGenre::Groove, difficulty: 3, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 84, swing_bps: 5800, step_count: 16, steps: S_NEOSOUL_POCKET },
    RhythmPatternDef { id: "strum-motown-backbeat", title: "Motown Backbeat", category: PatternCategory::Strum, genre: PatternGenre::Groove, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 108, swing_bps: 5000, step_count: 8, steps: S_MOTOWN_BACKBEAT },
    RhythmPatternDef { id: "strum-calypso-groove", title: "Calypso Syncopated", category: PatternCategory::Strum, genre: PatternGenre::Groove, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 110, swing_bps: 5000, step_count: 8, steps: S_CALYPSO_GROOVE },
    RhythmPatternDef { id: "strum-bossa-comp", title: "Bossa Nova Comping", category: PatternCategory::Strum, genre: PatternGenre::LatinJazz, difficulty: 3, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 116, swing_bps: 5000, step_count: 8, steps: S_BOSSA_COMP },
    RhythmPatternDef { id: "strum-rumba-flamenca", title: "Rumba Flamenca", category: PatternCategory::Strum, genre: PatternGenre::LatinJazz, difficulty: 3, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 108, swing_bps: 5000, step_count: 16, steps: S_RUMBA_FLAMENCA },
    RhythmPatternDef { id: "strum-freddie-green", title: "Freddie Green 4/4 Swing", category: PatternCategory::Strum, genre: PatternGenre::LatinJazz, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 132, swing_bps: 6600, step_count: 8, steps: S_FREDDIE_GREEN },
    RhythmPatternDef { id: "strum-bolero-latin", title: "Latin Bolero", category: PatternCategory::Strum, genre: PatternGenre::LatinJazz, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 84, swing_bps: 5000, step_count: 8, steps: S_BOLERO_LATIN },
    RhythmPatternDef { id: "strum-uke-hawaiian", title: "Hawaiian Island Sway", category: PatternCategory::Strum, genre: PatternGenre::Ukulele, difficulty: 1, instrument_hint: 2, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 94, swing_bps: 5000, step_count: 8, steps: S_UKE_HAWAIIAN },
    RhythmPatternDef { id: "strum-uke-triplet-roll", title: "Ukulele Triplet Roll", category: PatternCategory::Strum, genre: PatternGenre::Ukulele, difficulty: 3, instrument_hint: 2, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 3, default_bpm: 88, swing_bps: 5000, step_count: 12, steps: S_UKE_TRIPLET_ROLL },
    RhythmPatternDef { id: "strum-uke-formby-split", title: "Formby Split-Stroke", category: PatternCategory::Strum, genre: PatternGenre::Ukulele, difficulty: 3, instrument_hint: 2, time_sig_num: 2, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 112, swing_bps: 5000, step_count: 8, steps: S_UKE_FORMBY_SPLIT },

    // --- 18 New Fingerpicking Patterns (indices 44..61) ---
    RhythmPatternDef { id: "pick-giuliani-1", title: "Giuliani Etude #1", category: PatternCategory::Fingerpick, genre: PatternGenre::Classical, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 72, swing_bps: 5000, step_count: 16, steps: P_GIULIANI_1 },
    RhythmPatternDef { id: "pick-giuliani-2", title: "Giuliani Etude #2", category: PatternCategory::Fingerpick, genre: PatternGenre::Classical, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 88, swing_bps: 5000, step_count: 8, steps: P_GIULIANI_2 },
    RhythmPatternDef { id: "pick-carcassi-68", title: "Carcassi 6/8 Arpeggio", category: PatternCategory::Fingerpick, genre: PatternGenre::Classical, difficulty: 2, instrument_hint: 1, time_sig_num: 6, time_sig_den: 8, compound_6_8: true, bpm_ref: 1, subdivision: 3, default_bpm: 62, swing_bps: 5000, step_count: 6, steps: P_CARCASSI_68 },
    RhythmPatternDef { id: "pick-tremolo-prep", title: "Tremolo Prep (p-a-m-i)", category: PatternCategory::Fingerpick, genre: PatternGenre::Classical, difficulty: 3, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 4, default_bpm: 64, swing_bps: 5000, step_count: 16, steps: P_TREMOLO_PREP },
    RhythmPatternDef { id: "pick-dust-in-wind", title: "Dust-in-the-Wind Travis", category: PatternCategory::Fingerpick, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 94, swing_bps: 5000, step_count: 8, steps: P_DUST_IN_WIND },
    RhythmPatternDef { id: "pick-travis-inside-out", title: "Inside-Out Travis", category: PatternCategory::Fingerpick, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 90, swing_bps: 5000, step_count: 8, steps: P_TRAVIS_INSIDE_OUT },
    RhythmPatternDef { id: "pick-carter-melody", title: "Carter Melody Pick", category: PatternCategory::Fingerpick, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 96, swing_bps: 5000, step_count: 8, steps: P_CARTER_MELODY },
    RhythmPatternDef { id: "pick-bum-ditty", title: "Clawhammer Bum-Ditty", category: PatternCategory::Fingerpick, genre: PatternGenre::Folk, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 100, swing_bps: 5000, step_count: 8, steps: P_BUM_DITTY },
    RhythmPatternDef { id: "pick-slap-fingerstyle", title: "Fingerstyle Slap-Pick", category: PatternCategory::Fingerpick, genre: PatternGenre::Pop, difficulty: 3, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 88, swing_bps: 5000, step_count: 8, steps: P_SLAP_FINGERSTYLE },
    RhythmPatternDef { id: "pick-pinch-block", title: "Pinch-Block Comping", category: PatternCategory::Fingerpick, genre: PatternGenre::Pop, difficulty: 1, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 84, swing_bps: 5000, step_count: 8, steps: P_PINCH_BLOCK },
    RhythmPatternDef { id: "pick-waterfall-desc", title: "Waterfall Descending", category: PatternCategory::Fingerpick, genre: PatternGenre::Pop, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 86, swing_bps: 5000, step_count: 8, steps: P_WATERFALL_DESC },
    RhythmPatternDef { id: "pick-broken-triads", title: "Broken Triads", category: PatternCategory::Fingerpick, genre: PatternGenre::Pop, difficulty: 2, instrument_hint: 0, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 84, swing_bps: 5000, step_count: 8, steps: P_BROKEN_TRIADS },
    RhythmPatternDef { id: "pick-delta-blues", title: "Delta Blues Thumb", category: PatternCategory::Fingerpick, genre: PatternGenre::LatinJazz, difficulty: 2, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 92, swing_bps: 6400, step_count: 8, steps: P_DELTA_BLUES },
    RhythmPatternDef { id: "pick-piedmont-rag", title: "Piedmont Ragtime", category: PatternCategory::Fingerpick, genre: PatternGenre::LatinJazz, difficulty: 3, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 104, swing_bps: 6200, step_count: 8, steps: P_PIEDMONT_RAG },
    RhythmPatternDef { id: "pick-walking-jazz", title: "Walking-Bass Chord-Melody", category: PatternCategory::Fingerpick, genre: PatternGenre::LatinJazz, difficulty: 3, instrument_hint: 1, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 110, swing_bps: 6400, step_count: 8, steps: P_WALKING_JAZZ },
    RhythmPatternDef { id: "pick-uke-island-arp", title: "Uke Island Arpeggio", category: PatternCategory::Fingerpick, genre: PatternGenre::Ukulele, difficulty: 1, instrument_hint: 2, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 92, swing_bps: 5000, step_count: 8, steps: P_UKE_ISLAND_ARP },
    RhythmPatternDef { id: "pick-uke-hawaiian-waltz", title: "Hawaiian Pinch-Waltz", category: PatternCategory::Fingerpick, genre: PatternGenre::Ukulele, difficulty: 2, instrument_hint: 2, time_sig_num: 3, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 102, swing_bps: 5000, step_count: 6, steps: P_UKE_HAWAIIAN_WALTZ },
    RhythmPatternDef { id: "pick-uke-lowg-travis", title: "Low-G Folk Travis", category: PatternCategory::Fingerpick, genre: PatternGenre::Ukulele, difficulty: 2, instrument_hint: 2, time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_ref: 0, subdivision: 2, default_bpm: 90, swing_bps: 5000, step_count: 8, steps: P_UKE_LOWG_TRAVIS },
];

pub fn find_pattern_index(id: &str) -> Option<usize> {
    PATTERN_LIBRARY.iter().position(|p| p.id == id)
}

pub fn get_pattern(index: usize) -> Option<&'static RhythmPatternDef> {
    PATTERN_LIBRARY.get(index)
}

/// Find the nearest sounding string index to `preferred` (never returns a muted index if any
/// string in `frets[..n]` is sounding).
pub fn nearest_sounding_string(frets: &[i8], num_strings: usize, preferred: usize) -> Option<u8> {
    let n = num_strings.min(frets.len()).min(MAX_LIB_STRINGS);
    if n == 0 {
        return None;
    }
    let p = preferred.min(n - 1);
    if frets[p] >= 0 {
        return Some(p as u8);
    }
    for d in 1..n {
        if p >= d && frets[p - d] >= 0 {
            return Some((p - d) as u8);
        }
        if p + d < n && frets[p + d] >= 0 {
            return Some((p + d) as u8);
        }
    }
    None
}

/// Zero-alloc `VoiceRole` resolver shared by tests and `tonus-dsp::sequencer`.
#[allow(clippy::too_many_arguments)]
pub fn resolve_role_raw(
    frets: &[i8],
    num_strings: u8,
    primary_bass: u8,
    alt_bass: u8,
    lowest_bass: u8,
    role: VoiceRole,
) -> Option<u8> {
    let n = (num_strings as usize).min(frets.len()).min(MAX_LIB_STRINGS);
    if n == 0 {
        return None;
    }
    match role {
        VoiceRole::None => None,
        VoiceRole::BassRoot => nearest_sounding_string(frets, n, primary_bass as usize),
        VoiceRole::BassAlt => nearest_sounding_string(frets, n, alt_bass as usize),
        VoiceRole::BassLowest => nearest_sounding_string(frets, n, lowest_bass as usize),
        VoiceRole::High1 => nearest_sounding_string(frets, n, n.saturating_sub(1)),
        VoiceRole::High2 => nearest_sounding_string(frets, n, n.saturating_sub(2)),
        VoiceRole::High3 => nearest_sounding_string(frets, n, n.saturating_sub(3)),
        VoiceRole::High4 => nearest_sounding_string(frets, n, n.saturating_sub(4)),
        VoiceRole::Mid => {
            let pref = if n >= 6 && primary_bass == 0 {
                n.saturating_sub(4)
            } else {
                n.saturating_sub(3)
            };
            nearest_sounding_string(frets, n, pref)
        }
    }
}

pub fn resolve_role(voicing: &LibraryVoicing, role: VoiceRole) -> Option<u8> {
    resolve_role_raw(
        &voicing.frets,
        voicing.num_strings,
        voicing.primary_bass_string,
        voicing.alt_bass_string,
        voicing.lowest_bass_string,
        role,
    )
}

/// Resolve all target string indices for a `PatternStep` (zero heap alloc, deduplicated).
/// Returns count written to `out_strings`.
#[allow(clippy::too_many_arguments)]
pub fn resolve_step_strings_raw(
    open_midis: &[i32],
    frets: &[i8],
    num_strings: u8,
    primary_bass: u8,
    alt_bass: u8,
    lowest_bass: u8,
    step: &PatternStep,
    out_strings: &mut [u8; MAX_LIB_STRINGS],
) -> usize {
    let n = (num_strings as usize).min(frets.len()).min(open_midis.len()).min(MAX_LIB_STRINGS);
    if n == 0 {
        return 0;
    }
    match step.action {
        StepAction::Rest | StepAction::Tie | StepAction::Chuck => 0,
        StepAction::Pluck => {
            let mut count = 0usize;
            for &r in step.roles.iter().take((step.role_count as usize).min(MAX_STEP_ROLES)) {
                if let Some(si) = resolve_role_raw(frets, num_strings, primary_bass, alt_bass, lowest_bass, r) {
                    if !out_strings[..count].contains(&si) {
                        out_strings[count] = si;
                        count += 1;
                    }
                }
            }
            count
        }
        StepAction::StrumDown | StepAction::StrumUp => {
            // Collect sounding (midi, string_index) sorted low -> high pitch so BassOnly / TrebleOnly
            // behave musically accurately even on re-entrant High-G ukulele!
            let mut sounding: [(i32, u8); MAX_LIB_STRINGS] = [(0, 0); MAX_LIB_STRINGS];
            let mut sc = 0usize;
            for s in 0..n {
                if frets[s] >= 0 {
                    sounding[sc] = (open_midis[s] + frets[s] as i32, s as u8);
                    sc += 1;
                }
            }
            for i in 1..sc {
                let key = sounding[i];
                let mut j = i;
                while j > 0 && sounding[j - 1].0 > key.0 {
                    sounding[j] = sounding[j - 1];
                    j -= 1;
                }
                sounding[j] = key;
            }
            let slice = match step.target_mode {
                StringTarget::BassOnly => {
                    let take = if sc >= 5 { 3 } else { 2 }.min(sc);
                    &sounding[..take]
                }
                StringTarget::TrebleOnly => {
                    let take = if sc >= 5 { 4 } else { 3 }.min(sc);
                    &sounding[sc.saturating_sub(take)..sc]
                }
                StringTarget::AllStrings | StringTarget::ExplicitRoles => &sounding[..sc],
            };
            let mut count = 0usize;
            for &(_, si) in slice {
                out_strings[count] = si;
                count += 1;
            }
            count
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord_library::{primary_voicing, ChordInstrument};

    #[test]
    fn pattern_library_has_exact_62_unique_patterns_and_valid_steps() {
        assert_eq!(PATTERN_LIBRARY.len(), 62);
        let strum_count = PATTERN_LIBRARY.iter().filter(|p| p.category == PatternCategory::Strum).count();
        let pick_count = PATTERN_LIBRARY.iter().filter(|p| p.category == PatternCategory::Fingerpick).count();
        assert_eq!(strum_count, 36);
        assert_eq!(pick_count, 26);

        // Preserve first 20 legacy IDs verbatim in exact index order
        assert_eq!(PATTERN_LIBRARY[0].id, "strum-folk-basic");
        assert_eq!(PATTERN_LIBRARY[1].id, "strum-folk-island");
        assert_eq!(PATTERN_LIBRARY[14].id, "pick-travis");
        assert_eq!(PATTERN_LIBRARY[19].id, "pick-uke-cima");

        for (i, p) in PATTERN_LIBRARY.iter().enumerate() {
            assert_eq!(p.steps.len(), p.step_count as usize, "step count mismatch on {}", p.id);
            assert!(p.id.len() <= 31, "pattern id too long for C-ABI: {}", p.id);
            assert!(p.title.len() <= 39, "pattern title too long for C-ABI: {}", p.title);
            assert!((1..=3).contains(&p.difficulty), "invalid difficulty on {}", p.id);
            assert!(p.step_count >= 4 && p.step_count <= MAX_PATTERN_STEPS as u8);

            let expected_steps = if p.compound_6_8 && p.bpm_ref == 1 {
                if p.time_sig_num == 12 { 12usize } else { 6usize }
            } else {
                (p.time_sig_num as usize) * (p.subdivision as usize)
            };
            assert_eq!(
                p.steps.len(),
                expected_steps,
                "bar step math mismatch on {} ({}/{} sub={})",
                p.id, p.time_sig_num, p.time_sig_den, p.subdivision
            );
            assert!(p.steps.iter().any(|s| !matches!(s.action, StepAction::Rest | StepAction::Tie)));

            for other in PATTERN_LIBRARY.iter().skip(i + 1) {
                assert_ne!(p.id, other.id, "duplicate pattern id {}", p.id);
            }
        }
    }

    #[test]
    fn inv_zero_dead_string_across_all_patterns_roots_instruments_and_qualities() {
        let instruments = [
            ChordInstrument::GuitarStandard,
            ChordInstrument::UkuleleHighG,
            ChordInstrument::UkuleleLowG,
        ];
        // Test core qualities: maj(0), m(1), 7(2), maj7(3), m7(4), sus4(5), add9(6)
        let qualities = [0u8, 1, 2, 3, 4, 5, 6];
        let mut out = [0u8; MAX_LIB_STRINGS];

        for pat in PATTERN_LIBRARY {
            for inst in instruments {
                for root in 0..12u8 {
                    for q in qualities {
                        let v = primary_voicing(inst, root, q, -1).unwrap();
                        for (si, step) in pat.steps.iter().enumerate() {
                            if matches!(step.action, StepAction::Rest | StepAction::Tie | StepAction::Chuck) {
                                continue;
                            }
                            let c = resolve_step_strings_raw(
                                inst.open_midis(),
                                &v.frets,
                                v.num_strings,
                                v.primary_bass_string,
                                v.alt_bass_string,
                                v.lowest_bass_string,
                                step,
                                &mut out,
                            );
                            assert!(
                                c >= 1,
                                "dead step: pat={} step={si} inst={inst:?} root={root} q={q} frets={:?}",
                                pat.id,
                                &v.frets[..v.num_strings as usize]
                            );
                            for (a, &idx_a) in out[..c].iter().enumerate() {
                                assert!(idx_a < v.num_strings);
                                assert!(v.frets[idx_a as usize] >= 0, "resolved muted string {idx_a} in {}", pat.id);
                                for &idx_b in &out[a + 1..c] {
                                    assert_ne!(idx_a, idx_b, "duplicate string {idx_a} in pinch step {}", pat.id);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
