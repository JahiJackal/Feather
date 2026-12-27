use super::*;
fn check_crop(model: &Model) {
    let full = [320, 384];
    let expected = model.source.as_ref().unwrap().render(Region::whole(full));
    let region = Region::padded(full, [3, 11], [225, 300]);
    let crop = model.source.as_ref().unwrap().render(region);
    assert_eq!(crop.size, region.size);
    assert!(crop.pixels.iter().any(|p| p.a() > 0));
    assert!(crop.pixels.iter().any(|p| p.a() < 255));
    let mut mismatches = 0;
    for y in 0..crop.height() {
        for x in 0..crop.width() {
            let src = expected[(x + region.origin[0], y + region.origin[1])];
            let dest = crop[(x, y)];
            if src
                .to_array()
                .into_iter()
                .zip(dest.to_array())
                .any(|(a, b)| a.abs_diff(b) > 1)
            {
                mismatches += 1;
            }
        }
    }
    // Allow rounding of barycentric coordinates along triangle edges.
    assert!(mismatches < 10, "{mismatches} pixels differ in the crop");
}

#[test]
fn both_views_have_three_regions_and_transparent_background() {
    for surface in raster::project() {
        let image = shade(&surface, [[255, 0, 0], [0, 255, 0], [0, 0, 255]], 1.);
        assert_eq!(image.pixels[0], Color32::TRANSPARENT);
        assert!(image.pixels.iter().any(|c| (1..255).contains(&c.a())));
        let [w, h] = image.size;
        for (row, channel) in [(h / 10, 1), (h / 3, 0), (h * 4 / 5, 2)] {
            assert!(image.pixels[row * w..(row + 1) * w]
                .iter()
                .any(|c| c.to_array()[channel] > 120));
        }
    }
}

#[test]
fn measurement_starts_one_quarter_up_the_original_obj() {
    for (surface, width) in raster::project().into_iter().zip([0.08251998, 0.11390074]) {
        assert!((surface.length - 0.3830453 * 0.75).abs() < 1e-6);
        assert!((surface.width - width).abs() < 1e-6);
        let bottom = surface
            .pixels
            .rchunks_exact(raster::SIZE[0])
            .next()
            .unwrap();
        assert!(bottom.iter().any(|sample| sample.normal != [0; 3]));
    }
}

#[test]
fn scaling_reuses_projections_and_releases_them_on_close() {
    let ctx = Context::default();
    let colors = tones(&GeneralSettings::default());
    let auto = Model::new(&ctx, 20., None, false, colors);
    check_crop(&auto);
    let explicit = Model::new(&ctx, 10., Some(2.8), false, colors);
    assert_eq!(auto.texture().id(), explicit.texture().id());
    assert!((auto.aspect() - explicit.aspect()).abs() < 1e-6);
    let side = Model::new(&ctx, 20., Some(5.), true, colors);
    let wider = Model::new(&ctx, 20., Some(10.), true, colors);
    assert!((side.aspect() * 2. - wider.aspect()).abs() < 1e-6);
    assert_ne!(side.texture().id(), auto.texture().id());
    let mut changed = colors;
    changed[1] = [12, 34, 56];
    let recolored = Model::new(&ctx, 20., None, false, changed);
    assert_ne!(auto.texture().id(), recolored.texture().id());
    let original = Model::new(&ctx, 20., None, false, colors);
    assert_eq!(auto.texture().id(), original.texture().id());
    clear_cache(&ctx);
    assert!(ctx.data(|d| d.get_temp::<Shared>(Id::new(CACHE))).is_none());
}

#[test]
fn foot_model_renders_both_views_updates_on_alignment_and_clears_cache() {
    let ctx = Context::default();
    let colors = tones(&GeneralSettings::default());
    let sole = Model::new_foot(&ctx, FootPose::Sole, colors, None);
    let top = Model::new_foot(&ctx, FootPose::Top, colors, None);
    let side = Model::new_foot(&ctx, FootPose::SideUp, colors, None);
    check_crop(&sole);
    check_crop(&side);
    let side_down = Model::new_foot(&ctx, FootPose::SideDown, colors, None);
    assert!(!sole.horizontal_source());
    assert!(!top.horizontal_source());
    assert!(side.horizontal_source());
    assert!(!side_down.horizontal_source());
    assert!((0.25..0.65).contains(&sole.aspect()));
    assert!((0.25..0.65).contains(&top.aspect()));
    assert!((0.35..0.85).contains(&side.aspect()));
    assert!(side_down.aspect() > 1.0);
    assert!((side_down.aspect() * side_down.height_scale() - 1.0).abs() < 1e-4);
    assert_ne!(sole.texture().id(), top.texture().id());
    assert_ne!(sole.texture().id(), side.texture().id());
    assert_ne!(top.texture().id(), side.texture().id());
    // SideDown reuses the exact cached SideUp texture without re-rasterizing
    assert_eq!(side.texture().id(), side_down.texture().id());

    // Cached reuse for identical alignment & tone
    let sole_again = Model::new_foot(&ctx, FootPose::Sole, colors, None);
    assert_eq!(sole.texture().id(), sole_again.texture().id());

    // Custom nail color produces a distinct shaded texture
    let painted = Model::new_foot(&ctx, FootPose::Sole, colors, Some([220, 30, 70]));
    assert_ne!(sole.texture().id(), painted.texture().id());

    // Live alignment change invalidates and re-projects only the affected view
    let mut align = get_foot_alignment(&ctx);
    align.sole.roll_deg += 8.0;
    set_foot_alignment(&ctx, align);
    let sole_rotated = Model::new_foot(&ctx, FootPose::Sole, colors, None);
    let side_unchanged = Model::new_foot(&ctx, FootPose::SideUp, colors, None);
    assert_ne!(sole.texture().id(), sole_rotated.texture().id());
    assert_eq!(side.texture().id(), side_unchanged.texture().id());

    clear_cache(&ctx);
    assert!(ctx
        .data(|d| d.get_temp::<SharedFoot>(Id::new(FOOT_CACHE)))
        .is_none());
}
