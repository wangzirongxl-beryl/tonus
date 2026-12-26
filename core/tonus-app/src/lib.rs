//! Shared Tonus control-plane kernel (`cabi-bytes` v1).
//!
//! Owns all non-RT app state, capo FSM, tuner lock, metronome/transport policy, trainer
//! progress/streaks, persistence migration, and shared visual fixtures.

pub mod capo_fsm;
pub mod ffi;
pub mod fixtures;
pub mod state;
pub mod trainer_chords;
pub mod transport_metro;
pub mod tuner_lock;
pub mod tuning_catalog;
pub mod types;

pub use ffi::{
    spina_buf_free, spina_kernel_abi_version, spina_kernel_close, spina_kernel_dispatch,
    spina_kernel_open, spina_kernel_poll_effects, spina_kernel_snapshot, SpinaBuf,
    SpinaKernelHandle,
};
