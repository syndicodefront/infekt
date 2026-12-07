use std::collections::VecDeque;

use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::{Point, Rectangle, Renderer, Size};
use image::GrayImage;

use crate::core::nfo_renderer_grid::NfoRendererGrid;
use crate::gui::block_geometry::block_geometry;
use crate::gui::utils::to_iced_color;
use crate::settings::NfoRenderSettings;

const TILE: i32 = 256;

fn sample_step(radius: u16) -> i32 {
    match radius {
        0..=7 => 1,
        8..=15 => 2,
        _ => 4,
    }
}
// Includes one sample of filtering gutter on each side: at most 31 MiB of mask and RGBA data.
const MAX_TILES: usize = 96;

#[derive(Default)]
pub(super) struct GlowCache {
    #[cfg(test)]
    pub(super) misses: usize,
    key: Option<(u64, u16, u16, u16)>,
    tiles: VecDeque<((i32, i32), Tile)>,
}

#[derive(Default)]
struct Tile {
    coverage: Option<GrayImage>,
    tinted: Option<([u8; 4], Handle)>,
}

impl Tile {
    fn image(&mut self, color: [u8; 4]) -> Option<&Handle> {
        let mask = self.coverage.as_ref()?;
        if self.tinted.as_ref().is_none_or(|(c, _)| *c != color) {
            let mut pixels = Vec::with_capacity(mask.len() * 4);
            for &coverage in mask.as_raw() {
                let alpha = (u16::from(coverage) * u16::from(color[3]) + 127) / 255;
                pixels.extend_from_slice(&[color[0], color[1], color[2], alpha as u8]);
            }
            self.tinted = Some((
                color,
                Handle::from_rgba(mask.width(), mask.height(), pixels),
            ));
        }
        self.tinted.as_ref().map(|(_, handle)| handle)
    }
}

impl GlowCache {
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.tiles
            .iter()
            .filter_map(|(_, tile)| tile.coverage.as_ref())
            .map(|mask| mask.len() * 5)
            .sum()
    }

    pub(super) fn draw(
        &mut self,
        renderer: &mut Renderer,
        grid: &NfoRendererGrid,
        settings: &NfoRenderSettings,
        bounds: Rectangle,
        viewport: Rectangle,
    ) {
        let radius = settings.blur_radius;
        let width = settings.enhanced_view_block_width;
        let height = settings.enhanced_view_block_height;
        let key = (grid.id, width, height, radius);
        if self.key != Some(key) {
            self.tiles.clear();
            self.key = Some(key);
        }
        let color = to_iced_color(settings.blur_color).into_rgba8();
        let Some(visible) = bounds
            .expand(f32::from(radius) + 12.0)
            .intersection(&viewport)
        else {
            return;
        };
        let indices = |min: f32, extent: f32, origin: f32| {
            ((min - origin) / TILE as f32).floor() as i32
                ..((min + extent - origin) / TILE as f32).ceil() as i32
        };
        for row in indices(visible.y, visible.height, bounds.y) {
            for col in indices(visible.x, visible.width, bounds.x) {
                let pos = (col, row);
                let tile = if let Some(index) = self.tiles.iter().position(|(p, _)| *p == pos) {
                    self.tiles.remove(index).unwrap().1
                } else {
                    #[cfg(test)]
                    {
                        self.misses += 1;
                    }
                    if self.tiles.len() == MAX_TILES {
                        self.tiles.pop_front();
                    }
                    Tile {
                        coverage: coverage(
                            grid,
                            width,
                            height,
                            radius,
                            col * TILE,
                            row * TILE,
                            TILE,
                        ),
                        tinted: None,
                    }
                };
                self.tiles.push_back((pos, tile));
                if let Some(handle) = self.tiles.back_mut().unwrap().1.image(color) {
                    let rect = Rectangle::new(
                        Point::new(
                            bounds.x + (col * TILE) as f32,
                            bounds.y + (row * TILE) as f32,
                        ),
                        Size::new(TILE as f32, TILE as f32),
                    );
                    if let Some(clip) = rect.intersection(&viewport) {
                        renderer.draw_image(
                            Image::new(handle.clone()),
                            rect.expand(sample_step(radius) as f32),
                            clip,
                        );
                    }
                }
            }
        }
    }
}

// Sample broad, low-frequency halos at lower resolution. All tiles share a
// document-relative sample grid, independent of scrolling and monitor DPI.
fn coverage(
    grid: &NfoRendererGrid,
    width: u16,
    height: u16,
    radius: u16,
    x: i32,
    y: i32,
    extent: i32,
) -> Option<GrayImage> {
    let step = sample_step(radius);
    let sigma = (f32::from(radius) / 3.0 / step as f32).max(0.5);
    // Three box passes in fast_blur, allowing rounding in each pass.
    let pad = 1 + 3 * (sigma.ceil() as i32 + 2);
    let origin_x = x - pad * step;
    let origin_y = y - pad * step;
    let size = extent / step + 2 * pad;
    let mut mask = None;
    let scale = step as f64;
    let end_y = origin_y + size * step;
    let first = grid
        .lines
        .partition_point(|line| ((line.row + 1) * height as usize) as i64 <= i64::from(origin_y));
    for line in grid.lines[first..]
        .iter()
        .take_while(|line| ((line.row * height as usize) as i64) < i64::from(end_y))
    {
        for group in &line.block_groups {
            let start_col = origin_x.max(0) as usize / usize::from(width);
            let end_col = (origin_x + size * step).max(0) as usize;
            let start = start_col.saturating_sub(group.col).min(group.blocks.len());
            let end = end_col
                .div_ceil(usize::from(width))
                .saturating_sub(group.col)
                .min(group.blocks.len());
            for (offset, shape) in group.blocks[start..end].iter().enumerate() {
                let Some((rect, shade)) = block_geometry(shape) else {
                    continue;
                };
                let left = ((group.col + start + offset) as f64 * f64::from(width)
                    - f64::from(origin_x))
                    / scale;
                let top = (line.row as f64 * f64::from(height) - f64::from(origin_y)) / scale;
                let w = f64::from(width) / scale;
                let h = f64::from(height) / scale;
                let (x0, x1) = (left + rect.left * w, left + rect.right * w);
                let (y0, y1) = (top + rect.top * h, top + rect.bottom * h);
                let mask = mask.get_or_insert_with(|| GrayImage::new(size as u32, size as u32));
                for py in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(size) {
                    let dy = y1.min(f64::from(py + 1)) - y0.max(f64::from(py));
                    for px in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(size) {
                        let dx = x1.min(f64::from(px + 1)) - x0.max(f64::from(px));
                        let pixel = mask.get_pixel_mut(px as u32, py as u32);
                        pixel[0] = pixel[0]
                            .saturating_add((dx * dy * f64::from(shade) * 255.0).round() as u8);
                    }
                }
            }
        }
    }
    let blurred = image::imageops::fast_blur(&mask?, sigma);
    let edge = (extent / step + 2) as u32;
    let pad = pad - 1; // Keep one sample outside each edge for bilinear filtering.
    Some(image::imageops::crop_imm(&blurred, pad as u32, pad as u32, edge, edge).to_image())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::nfo_renderer_grid::{
        NfoRendererBlockGroup, NfoRendererBlockShape as Shape, NfoRendererLine,
    };

    #[test]
    fn straight_edge_has_fixed_spread_at_double_zoom() {
        let grid = NfoRendererGrid {
            width: 64,
            height: 128,
            id: 1,
            has_blocks: true,
            lines: (0..128)
                .map(|row| NfoRendererLine {
                    row,
                    text_flights: vec![],
                    links: vec![],
                    block_groups: vec![NfoRendererBlockGroup {
                        col: 0,
                        blocks: vec![Shape::FullBlock; 64],
                    }],
                })
                .collect(),
        };
        let mut previous_spread = 0;
        for radius in [1, 8, 15, 24, 48] {
            let normal = coverage(&grid, 7, 12, radius, -128, 0, 256).unwrap();
            let zoomed = coverage(&grid, 14, 24, radius, -128, 0, 256).unwrap();
            let y = normal.height() / 2;
            for x in 0..normal.width() {
                assert_eq!(normal.get_pixel(x, y), zoomed.get_pixel(x, y));
            }
            let step = sample_step(radius) as u32;
            let edge = 128 / step + 1;
            let spread = (0..edge)
                .filter(|&x| normal.get_pixel(x, y)[0] >= 4)
                .count() as u32
                * step;
            assert!(spread > previous_spread, "radius {radius}, spread {spread}");
            previous_spread = spread;
        }
    }

    #[test]
    fn padded_tiles_match_single_mask_at_both_boundaries() {
        let grid = NfoRendererGrid {
            width: 48,
            height: 110,
            id: 1,
            has_blocks: true,
            lines: (90..110)
                .map(|row| NfoRendererLine {
                    row,
                    text_flights: vec![],
                    links: vec![],
                    block_groups: vec![NfoRendererBlockGroup {
                        col: 23,
                        blocks: vec![
                            Shape::LowerHalf,
                            Shape::FullBlockLightShade,
                            Shape::BlackSquareSmall,
                            Shape::FullBlock,
                            Shape::RightHalf,
                        ],
                    }],
                })
                .collect(),
        };
        for radius in [1, 8, 15, 24, 48] {
            let step = sample_step(radius);
            let full = coverage(&grid, 10, 12, radius, 0, 944, 512).unwrap();
            assert!(full.as_raw().iter().any(|&a| a > 0));
            for dy in [0, 256] {
                for dx in [0, 256] {
                    let tile = coverage(&grid, 10, 12, radius, dx, 944 + dy, 256).unwrap();
                    for (x, y, pixel) in tile.enumerate_pixels() {
                        assert_eq!(
                            pixel,
                            full.get_pixel(x + (dx / step) as u32, y + (dy / step) as u32)
                        );
                    }
                }
            }
        }
    }
}
