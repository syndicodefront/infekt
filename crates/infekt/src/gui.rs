pub mod about_screen;
mod block_geometry;
pub mod main_view;
pub(crate) mod named_colors;
pub(crate) mod nfo_backdrop;
pub(crate) mod presentation_inspector;
pub(crate) mod shell_style;
mod utils;
mod widget;

pub(crate) use widget::adjacent_pair::AdjacentPair;
pub(crate) use widget::anchored_overlay::AnchoredOverlay;
pub(crate) use widget::backdrop_parallax::BackdropParallax;
