use super::Edit;

fn number(x: f64) -> String {
    format!("{x:.6}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

pub fn length(cm: f64) -> String {
    let (scale, unit) = if let Some(unit) = fchat_protocol::astronomical_unit(cm) {
        unit
    } else if cm >= 100_000. {
        (100_000., "km")
    } else if cm >= 100. {
        (100., "m")
    } else if cm >= 1. {
        (1., "cm")
    } else {
        (0.1, "mm")
    };
    format!("{} {unit}", number(cm / scale))
}

pub(super) fn describe(edits: &[Edit], before: f64, after: f64, target: Option<&str>) -> String {
    let ratio = after / before;
    let larger = ratio > 1.;
    let verb = match (target, larger) {
        (Some(name), true) => format!("made {name} grow"),
        (Some(name), false) => format!("made {name} shrink"),
        (None, true) => "grew".into(),
        (None, false) => "shrank".into(),
    };
    if edits.last() == Some(&Edit::Reset) {
        return match target {
            Some(name) => format!("restored {name} to their original size"),
            None => "returned to their original size".into(),
        };
    }
    if edits.iter().all(|e| matches!(e, Edit::Add(_))) {
        return format!("{verb} by {}", length((after - before).abs()));
    }
    if edits.iter().all(|e| matches!(e, Edit::Percent(_))) {
        return format!("{verb} by {}%", number((ratio - 1.).abs() * 100.));
    }
    if edits.iter().all(|e| matches!(e, Edit::Multiply(_))) {
        for (multiple, word, fraction) in [
            (2., "doubled", "half"),
            (3., "tripled", "a third of"),
            (4., "quadrupled", "a quarter of"),
        ] {
            if (ratio - multiple).abs() < 1e-10 {
                return match target {
                    Some(name) => format!("{word} {name}'s size"),
                    None => format!("{word} in size"),
                };
            }
            if (1. / ratio - multiple).abs() < 1e-10 {
                return format!("{verb} to {fraction} their size");
            }
        }
        if ratio >= 0.000001 {
            return format!("{verb} to {} times their size", number(ratio));
        }
    }
    format!("{verb} from {} to {}", length(before), length(after))
}
