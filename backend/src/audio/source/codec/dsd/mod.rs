//! DSD 1 bit : description commune aux conteneurs DSF et DFF, et flux DST des DFF.
mod dsd_layout;
mod dst_layout;
pub(in crate::audio) use dsd_layout::{DsdInterleave, DsdLayout};
pub(in crate::audio) use dst_layout::DstLayout;
