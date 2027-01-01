use super::*;

#[test]
fn test_imperial_to_metric_layouts() {
    let m1 = find_measurements("Height is 1'6\" tall");
    assert_eq!(m1.len(), 1);
    assert_eq!(m1[0].original, "1'6\"");
    assert_eq!(m1[0].converted, "45.7 cm");

    let m2 = find_measurements("About 1 foot 6 inches long");
    assert_eq!(m2.len(), 1);
    assert_eq!(m2[0].original, "1 foot 6 inches");
    assert_eq!(m2[0].converted, "45.7 cm");

    let m3 = find_measurements("5' 10\" or 5 feet, 10 inches or 5ft 10in");
    assert_eq!(m3.len(), 3);
    assert_eq!(m3[0].converted, "177.8 cm (1.78 m)");
    assert_eq!(m3[1].converted, "177.8 cm (1.78 m)");
    assert_eq!(m3[2].converted, "177.8 cm (1.78 m)");

    let m4 = find_measurements("8.5\" and 12 inches and 6 feet");
    assert_eq!(m4.len(), 3);
    assert_eq!(m4[0].converted, "21.6 cm");
    assert_eq!(m4[1].converted, "30.5 cm");
    assert_eq!(m4[2].converted, "182.9 cm (1.83 m)");
}

#[test]
fn test_metric_to_imperial_and_weights() {
    let m1 = find_measurements("180 cm tall, 1.75m wide, 25 mm thick");
    assert_eq!(m1.len(), 3);
    assert_eq!(m1[0].converted, "5'10.9\" (70.9 in)");
    assert_eq!(m1[1].converted, "5'8.9\" (68.9 in)");
    assert_eq!(m1[2].converted, "0.98\" (0.98 in)");

    let m2 = find_measurements("18 cm");
    assert_eq!(m2.len(), 1);
    assert_eq!(m2[0].converted, "7.1\" (7.1 in)");

    let m3 = find_measurements("150 lbs / 70 kg");
    assert_eq!(m3.len(), 2);
    assert_eq!(m3[0].converted, "68 kg");
    assert_eq!(m3[1].converted, "154.3 lbs");
}

#[test]
fn test_false_positive_guards() {
    assert!(find_measurements("1 in 10 people like soft left turns in 2026").is_empty());
}

#[test]
fn test_visualiser_link_labels_and_compound_metric() {
    let (lbl1, cm1, _) = parse_visualiser_link_label("Visualiser: 5'2\"").unwrap();
    assert_eq!(lbl1, "5'2\"");
    assert!((cm1 - 157.48).abs() < 0.05);

    let (lbl2, cm2, _) = parse_visualiser_link_label("Visualiser: 1m50cm").unwrap();
    assert_eq!(lbl2, "1m50cm");
    assert!((cm2 - 150.0).abs() < 0.01);

    let (lbl3, cm3, _) = parse_visualiser_link_label("  visualizer:  1m 75  ").unwrap();
    assert_eq!(lbl3, "1m 75");
    assert!((cm3 - 175.0).abs() < 0.01);

    assert!(parse_visualiser_link_label("Regular link").is_none());
    assert!(parse_visualiser_link_label("Visualiser: not a size").is_none());
}

#[test]
fn visualiser_links_keep_micro_and_macro_sizes() {
    for cm in [
        0.001,
        0.007,
        1.791,
        377600.0,
        14_298_400_000.0,
        15_000_000_000.0,
        2. * fchat_protocol::AU_CM,
        100_000. * fchat_protocol::LIGHT_YEAR_CM,
        fchat_protocol::MAX_LENGTH_CM,
    ] {
        let tag = crate::visualize_presets::format_visualiser_bbcode("https://example.org/img", cm)
            .unwrap();
        let label = tag
            .split_once(']')
            .unwrap()
            .1
            .strip_suffix("[/url]")
            .unwrap();
        let (_, parsed, tooltip) = parse_visualiser_link_label(label).unwrap();
        assert!((parsed / cm - 1.).abs() < 1e-12, "{tag}");
        assert!(!tooltip.starts_with("0\""));
    }
    let sizes = find_measurements(".01 mm, 2 kilometres, 150001km, 93 Gly, 94 Gly");
    assert_eq!(sizes.len(), 4);
    assert_eq!(sizes[0].length_cm, Some(0.001));
    assert_eq!(sizes[1].length_cm, Some(200_000.0));
    assert_eq!(sizes[2].length_cm, Some(15_000_100_000.));
    assert_eq!(sizes[3].length_cm, Some(fchat_protocol::MAX_LENGTH_CM));
}
