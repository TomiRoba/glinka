//! The whole game without anything that belongs to one platform. A shell gives
//! it an OpenGL ES 2.0 context, touches and time, and plays what [`audio`] writes.

// Short numeric code reads better with plain indices and tuples.
#![allow(clippy::needless_range_loop, clippy::too_many_arguments, clippy::type_complexity, clippy::redundant_closure_call, clippy::manual_is_multiple_of, clippy::chunks_exact_to_as_chunks, unknown_lints)]

pub mod app;
pub mod audio;
pub mod crowd;
pub mod guests;
pub mod draw;
pub mod icons;
pub mod kiln;
pub mod lang;
pub mod life;
pub mod nature;
pub mod order;
pub mod paint;
pub mod rng;
pub mod room;
pub mod save;
pub mod scene;
pub mod tattoo;
pub mod ui;
pub mod vase;

pub use glam;
pub use glow;
