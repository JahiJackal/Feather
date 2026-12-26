//! Run with the normal map, overtex1, overtex2, overtex3 and destination PNG.
//! Store tangent X/Y and two independent region weights. Z and the remaining
//! weight can be reconstructed, so the app never decodes the full 4K layers.
use image::{GrayImage, Rgba, RgbaImage};
use std::path::PathBuf;

fn main() -> image::ImageResult<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [normal, first, second, third, out] = args.as_slice() else {
        panic!("expected normal mask1 mask2 mask3 output")
    };
    let normal = image::open(normal)?.into_rgb8();
    let (w, h) = normal.dimensions();
    let alpha = |file: &PathBuf| -> image::ImageResult<GrayImage> {
        let source = image::open(file)?.into_rgba8();
        assert_eq!(source.dimensions(), (2 * w, 2 * h));
        Ok(GrayImage::from_fn(w, h, |x, y| {
            let mut sum = 0u32;
            for dy in 0..2 {
                for dx in 0..2 {
                    sum += source[(2 * x + dx, 2 * y + dy)][3] as u32;
                }
            }
            image::Luma([((sum + 2) / 4) as u8])
        }))
    };
    let (a, b, c) = (alpha(first)?, alpha(second)?, alpha(third)?);
    RgbaImage::from_fn(w, h, |x, y| {
        let [nx, ny, _] = normal[(x, y)].0;
        let base = a[(x, y)][0] as f32 / 255.;
        let tip = b[(x, y)][0] as f32 / 255.;
        let root = c[(x, y)][0] as f32 / 255.;
        let weights = [base * (1. - tip) * (1. - root), tip * (1. - root), root];
        let total = weights.iter().sum::<f32>().max(0.001);
        let byte = |i: usize| (weights[i] * 255. / total).round() as u8;
        Rgba([nx, ny, byte(1), byte(2)])
    })
    .save(out)
}
