//! Controller host: SDL3 on every platform.
#[cfg(feature = "native")]
mod sdl;
#[cfg(feature = "native")]
pub use self::sdl::Controllers;
