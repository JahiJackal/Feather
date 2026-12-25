//! A mosaic is a selection of eicon tags with explicit row breaks.
#[derive(Debug)]
pub struct Mosaic<'a> {
    pub rows: Vec<Vec<&'a str>>,
}

impl<'a> Mosaic<'a> {
    pub fn parse(selection: &'a str) -> Option<Self> {
        let mut rows = Vec::new();
        let mut count = 0;
        for line in selection.trim().lines() {
            let mut rest = line.trim();
            let mut row = Vec::new();
            while !rest.is_empty() {
                rest = strip_tag(rest, "[eicon]")?;
                let (name, tail) = rest.split_at(rest.find('[')?);
                let name = name.trim();
                if !super::is_valid_name(name) {
                    return None;
                }
                row.push(name);
                count += 1;
                rest = strip_tag(tail, "[/eicon]")?.trim_start();
            }
            rows.push(row);
        }
        (count >= 2).then_some(Self { rows })
    }

    pub fn bbcode(&self) -> String {
        let mut text = String::new();
        for (i, row) in self.rows.iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            for name in row {
                text.push_str("[eicon]");
                text.push_str(name);
                text.push_str("[/eicon]");
            }
        }
        text
    }
}

fn strip_tag<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let (prefix, tail) = text.split_at_checked(tag.len())?;
    prefix.eq_ignore_ascii_case(tag).then_some(tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_row_order_and_repeated_tiles() {
        for (w, h) in [(2, 1), (1, 2), (2, 2), (3, 3)] {
            let text = vec!["[eicon]a[/eicon]".repeat(w); h].join("\n");
            let mosaic = Mosaic::parse(&text).unwrap();
            assert_eq!(mosaic.rows.len(), h);
            assert_eq!(mosaic.rows[0].len(), w);
            assert_eq!(mosaic.bbcode(), text);
        }
        let input = " [EICON]mary00[/EICON] [eicon]mary01[/eicon]\r\n[eicon]mary10[/eicon][eicon]mary11[/eicon] ";
        let mosaic = Mosaic::parse(input).unwrap();
        assert_eq!(mosaic.rows, [["mary00", "mary01"], ["mary10", "mary11"]]);
        assert_eq!(mosaic.bbcode(),"[eicon]mary00[/eicon][eicon]mary01[/eicon]\n[eicon]mary10[/eicon][eicon]mary11[/eicon]");
    }

    #[test]
    fn ignores_single_icons_partial_tags_and_mixed_content() {
        let pair = "[eicon]a[/eicon][eicon]b[/eicon]";
        for tail in [
            "hello",
            "[eicon]c",
            "[icon]x[/icon]",
            "🌙🌙",
            "[eicon][/eicon]",
        ] {
            assert!(Mosaic::parse(&format!("{pair}{tail}")).is_none());
        }
        assert!(Mosaic::parse("[eicon]a[/eicon]").is_none());
    }
}
