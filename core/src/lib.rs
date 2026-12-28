//! The whole game without anything that belongs to one platform. A shell gives
//! it an OpenGL ES 2.0 context, touches and time, and plays what [`audio`] writes.

pub mod app;
pub mod audio;
pub mod draw;
pub mod icons;
pub mod lang;
pub mod order;
pub mod paint;
pub mod rng;
pub mod room;
pub mod save;
pub mod scene;
pub mod ui;
pub mod vase;

pub use glam;
pub use glow;
