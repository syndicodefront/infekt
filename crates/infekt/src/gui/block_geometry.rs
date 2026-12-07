use crate::core::nfo_renderer_grid::NfoRendererBlockShape;

#[derive(Debug, Clone, Copy)]
pub(super) struct PixelRect {
    pub(super) left: f64,
    pub(super) top: f64,
    pub(super) right: f64,
    pub(super) bottom: f64,
}

impl PixelRect {
    pub(super) fn subrect(self, left: f64, top: f64, right: f64, bottom: f64) -> Self {
        let width = self.right - self.left;
        let height = self.bottom - self.top;

        Self {
            left: self.left + width * left,
            top: self.top + height * top,
            right: self.left + width * right,
            bottom: self.top + height * bottom,
        }
    }
}

pub(super) fn block_geometry(shape: &NfoRendererBlockShape) -> Option<(PixelRect, f32)> {
    let full = PixelRect {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };

    match shape {
        NfoRendererBlockShape::FullBlock => Some((full, 1.0)),
        NfoRendererBlockShape::FullBlockLightShade => Some((full, 90.0 / 255.0)),
        NfoRendererBlockShape::FullBlockMediumShade => Some((full, 140.0 / 255.0)),
        NfoRendererBlockShape::FullBlockDarkShade => Some((full, 190.0 / 255.0)),
        NfoRendererBlockShape::LowerHalf => Some((full.subrect(0.0, 0.5, 1.0, 1.0), 1.0)),
        NfoRendererBlockShape::UpperHalf => Some((full.subrect(0.0, 0.0, 1.0, 0.5), 1.0)),
        NfoRendererBlockShape::RightHalf => Some((full.subrect(0.5, 0.0, 1.0, 1.0), 1.0)),
        NfoRendererBlockShape::LeftHalf => Some((full.subrect(0.0, 0.0, 0.5, 1.0), 1.0)),
        NfoRendererBlockShape::BlackSquare => Some((full.subrect(0.125, 0.125, 0.875, 0.875), 1.0)),
        NfoRendererBlockShape::BlackSquareSmall => {
            Some((full.subrect(0.25, 0.25, 0.75, 0.75), 1.0))
        }
        NfoRendererBlockShape::NoBlock
        | NfoRendererBlockShape::Whitespace
        | NfoRendererBlockShape::WhitespaceInText => None,
    }
}
