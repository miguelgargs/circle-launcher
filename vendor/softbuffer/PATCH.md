# circle-launcher patch

This is the source of `softbuffer` 0.4.8 from crates.io, under MIT OR Apache-2.0. In `src/backends/wayland/buffer.rs`, both initial allocation and resize use `wl_shm::Format::Argb8888` instead of `Xrgb8888`. Iced's Tiny Skia renderer already writes premultiplied BGRA, so the change preserves the alpha byte for the Wayland compositor. This patched crate is used by this launcher, not a general-purpose Softbuffer drop-in for applications that don't initialize alpha.
