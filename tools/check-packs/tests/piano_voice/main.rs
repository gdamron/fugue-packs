//! The bundled piano voice, `fugue.instruments.piano`: a hammer pulse
//! into three resonator strings with a damper on their `damping` inputs.
//!
//! Each test loads the voice by path into a small piece, renders it with
//! fugue's `RenderEngine` at 48 kHz and measures what is heard at the
//! voice's default settings.

mod rig;

mod package;
mod sound;
