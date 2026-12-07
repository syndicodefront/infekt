use super::*;
use crate::core::nfo_renderer_grid::{NfoRendererBlockGroup, NfoRendererBlockShape as Shape};
use iced::advanced::renderer::{Headless, Renderer as _};
use iced::{Font, Pixels, Theme};
use palette::rgb::Rgba;
use std::time::Instant;

#[test]
fn loaded_art_uses_glow_color_and_preserves_opaque_foreground() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../regression_samples/valid_text/cp437/07988f5c791286b16a1dd90c1cb3ba82.in");
    let mut data = NfoData::new();
    data.load_from_file(&path).unwrap();
    let mut renderer = iced::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        Pixels(14.0),
        Some("tiny-skia"),
    ))
    .unwrap();
    let viewport = Rectangle::with_size(Size::new(604.0, 240.0));
    let settings = NfoRenderSettings {
        art_color: Rgba::new(0.9, 0.87, 1.0, 1.0),
        text_color: Rgba::new(0.7, 0.7, 0.7, 1.0),
        blur_color: Rgba::new(0.3, 0.45, 1.0, 1.0),
        ..Default::default()
    };
    let mut tree = Tree::empty();
    tree.state = tree::State::new(State::default());
    let mut frame = |enabled| {
        let view = EnhancedNfoView::new(
            Arc::new(NfoRenderSettings {
                blur_enabled: enabled,
                ..settings.clone()
            }),
            &data,
        );
        view.sync_cache(tree.state.downcast_mut());
        renderer.reset(viewport);
        let grid = data.get_renderer_grid().unwrap();
        let node = layout::Node::new(Size::new(
            grid.width as f32 * view.block_width_float,
            grid.height as f32 * view.block_height_float,
        ))
        .move_to(Point::new(20.0, 16.0));
        <EnhancedNfoView as Widget<(), Theme, Renderer>>::draw(
            &view,
            &tree,
            &mut renderer,
            &Theme::Dark,
            &Style::default(),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &viewport,
        );
        renderer.screenshot(Size::new(604, 240), 1.0, Color::BLACK)
    };
    let off = frame(false);
    let on = frame(true);
    let mut halo_pixels = 0;
    let mut solid_pixels = 0;
    for (old, new) in off.as_chunks::<4>().0.iter().zip(on.as_chunks::<4>().0) {
        if old[0] == 0 && new[2] > new[0] {
            halo_pixels += 1;
        }
        if old[0] == 230 {
            assert_eq!(old, new);
            solid_pixels += 1;
        }
    }
    assert!(halo_pixels > 100 && solid_pixels > 100);
}

// Run explicitly for release timing and headless GPU coverage.
#[test]
#[ignore = "requires a working graphics backend"]
fn profile_enhanced_glow() {
    let backend = std::env::var("GLOW_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into());
    let mut renderer = iced::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        Pixels(14.0),
        Some(&backend),
    ))
    .expect("requested backend");
    for (columns, rows, zoom) in [(80, 30, 1), (80, 2000, 1), (2000, 120, 3)] {
        let grid = NfoRendererGrid {
            width: columns,
            height: rows,
            has_blocks: true,
            id: 1,
            lines: (0..rows)
                .map(|row| NfoRendererLine {
                    row,
                    text_flights: vec![],
                    links: vec![],
                    block_groups: vec![NfoRendererBlockGroup {
                        col: 2,
                        blocks: vec![Shape::FullBlock; columns.min(80) - 2],
                    }],
                })
                .collect(),
        };
        let mut view = EnhancedNfoView {
            renderer_grid: Some(&grid),
            block_width_float: (7 * zoom) as f32,
            block_height_float: (12 * zoom) as f32,
            render_settings: Arc::new(NfoRenderSettings {
                enhanced_view_block_width: 7 * zoom,
                enhanced_view_block_height: 12 * zoom,
                art_color: Rgba::new(0.0, 1.0, 0.0, 1.0),
                blur_color: Rgba::new(1.0, 0.0, 0.0, 1.0),
                ..Default::default()
            }),
        };
        let mut tree = Tree::empty();
        tree.state = tree::State::new(State::default());
        let viewport = Rectangle::with_size(Size::new(768.0, 512.0));
        for (name, enabled, radius, y) in [
            ("off", false, 15, 0),
            ("first", true, 15, 0),
            ("cold scroll", true, 15, 256),
            ("warm scroll", true, 15, 0),
            ("recolor", true, 15, 0),
            ("radius drag", true, 24, 0),
        ] {
            let settings = Arc::make_mut(&mut view.render_settings);
            settings.blur_enabled = enabled;
            settings.blur_radius = radius;
            if name == "recolor" {
                settings.blur_color = Rgba::new(0.0, 0.0, 1.0, 1.0);
            }
            let state = tree.state.downcast_mut::<State>();
            view.sync_cache(state);
            let misses = state.glow.borrow().misses;
            let node = layout::Node::new(Size::new(
                columns as f32 * view.block_width_float,
                rows as f32 * view.block_height_float,
            ))
            .move_to(Point::new(24.0, 24.0 - y as f32));
            renderer.reset(viewport);
            let start = Instant::now();
            <EnhancedNfoView as Widget<(), Theme, Renderer>>::draw(
                &view,
                &tree,
                &mut renderer,
                &Theme::Dark,
                &Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &viewport,
            );
            let draw = start.elapsed();
            let pixels = renderer.screenshot(Size::new(768, 512), 1.0, Color::BLACK);
            let total = start.elapsed();
            let cache = tree.state.downcast_ref::<State>().glow.borrow();
            if matches!(name, "warm scroll" | "recolor") {
                assert_eq!(misses, cache.misses);
            }
            eprintln!(
                "{backend} {columns}x{rows} {name}: draw {draw:?}, with readback {total:?}, cache {} bytes",
                cache.bytes()
            );
            let x = 24 + 14 * usize::from(zoom);
            let pixel = |x: usize| &pixels[(60 * 768 + x) * 4..][..3];
            assert_eq!(pixel(x + 3), &[0, 255, 0], "foreground");
            let halo = pixel(x - 2);
            if enabled {
                assert!(
                    halo[if name == "recolor" || name == "radius drag" {
                        2
                    } else {
                        0
                    }] > 0,
                    "{name} halo {halo:?}"
                );
            } else {
                assert_eq!(halo, &[0, 0, 0]);
            }
        }
    }
}
