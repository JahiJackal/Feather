use super::*;

#[test]
fn test_basic_formatting_and_colors() {
    let p = BBCodeParser::chat();
    let nodes = p.parse("Hello [b][color=red]world[/color][/b]!");
    assert_eq!(
        nodes,
        vec![
            BBCodeNode::Text("Hello ".into()),
            BBCodeNode::Bold(vec![BBCodeNode::Color {
                color: BBCodeColor::Red,
                children: vec![BBCodeNode::Text("world".into())],
            }]),
            BBCodeNode::Text("!".into()),
        ]
    );
}

#[test]
fn test_noparse_and_autolink() {
    let p = BBCodeParser::chat();
    let nodes = p.parse("[noparse][b]raw[/b] https://example.com[/noparse] https://rust-lang.org");
    assert_eq!(
        nodes,
        vec![
            BBCodeNode::Text("[b]raw[/b] https://example.com ".into()),
            BBCodeNode::Url {
                href: "https://rust-lang.org".into(),
                label: "https://rust-lang.org".into(),
                domain: "rust-lang.org".into(),
            },
        ]
    );
}

#[test]
fn test_fchat_tags_and_sub_restrictions() {
    let p = BBCodeParser::chat();
    let nodes = p.parse("[user]Alice[/user] [eicon]wave[/eicon] [session=My Room]adh-123[/session] [sub][b]ok[/b][user]nope[/user][/sub]");
    assert_eq!(
        nodes,
        vec![
            BBCodeNode::User("Alice".into()),
            BBCodeNode::Text(" ".into()),
            BBCodeNode::EIcon("wave".into()),
            BBCodeNode::Text(" ".into()),
            BBCodeNode::Channel {
                id: "adh-123".into(),
                title: "My Room".into(),
            },
            BBCodeNode::Text(" ".into()),
            BBCodeNode::Sub(vec![
                BBCodeNode::Bold(vec![BBCodeNode::Text("ok".into())]),
                BBCodeNode::Text("[user]nope[/user]".into()),
            ]),
        ]
    );
}

#[test]
fn test_strip_notification() {
    assert_eq!(
        strip_bbcode_for_notification(
            "Hi [b]there[/b] [spoiler]secret[/spoiler] [eicon]wave[/eicon]"
        ),
        "Hi there ██████ :wave:"
    );
}

#[test]
fn test_standard_img_tag() {
    let std_p = BBCodeParser::standard();
    assert_eq!(
        std_p.parse("[img=42]Banner[/img]"),
        vec![BBCodeNode::InlineImage {
            id: "42".into(),
            alt: "Banner".into()
        }]
    );
    let chat_p = BBCodeParser::chat();
    assert_eq!(
        chat_p.parse("[img=42]Banner[/img]"),
        vec![BBCodeNode::Text("[img=42]Banner[/img]".into())]
    );
}

#[test]
fn test_truncate_bbcode_safe_never_splits_eicon_or_tags() {
    let ad = "[b][color=red][eicon]banner_part_one[/eicon][eicon]banner_part_two[/eicon] Hello world this is a long ad![/color][/b]";
    // Fits 1st eicon (4) + 2nd eicon (4) + " He" (3) = 11 -> stops cleanly without cutting eicons
    let t1 = truncate_bbcode_safe(ad, 6).expect("should truncate");
    assert_eq!(
        t1,
        "[b][color=red][eicon]banner_part_one[/eicon]...[/color][/b]"
    );
    // Verify it parses cleanly with zero leaked `[eicon]` raw text!
    let parsed = BBCodeParser::chat().parse(&t1);
    let debug = format!("{parsed:?}");
    assert!(!debug.contains("[eicon]"), "leaked raw bbcode: {debug}");

    // Short ad should not be truncated at all
    let short = "[eicon]long_eicon_name_one[/eicon][eicon]long_eicon_name_two[/eicon] Hi!";
    assert_eq!(truncate_bbcode_safe(short, 240), None);
}

#[test]
fn test_unaccepted_color_and_invalid_tags_hide_markup() {
    let p = BBCodeParser::chat();
    // Hex color (not in F-Chat's accepted color list) hides tags and renders children
    assert_eq!(
        p.parse("[color=#D6E4EF]Hello[/color]"),
        vec![BBCodeNode::Text("Hello".into())]
    );
    // Nested formatting inside unaccepted color still renders
    assert_eq!(
        p.parse("[color=#D6E4EF][b]Hello[/b][/color]"),
        vec![BBCodeNode::Bold(vec![BBCodeNode::Text("Hello".into())])]
    );
    // Empty unaccepted color hides cleanly
    assert_eq!(p.parse("[color=#D6E4EF][/color]"), Vec::<BBCodeNode>::new());
    // Unrenderable img param hides markup and keeps inner alt text
    assert_eq!(
        BBCodeParser::standard().parse("[img=notanumber]Banner[/img]"),
        vec![BBCodeNode::Text("Banner".into())]
    );
}

#[test]
fn test_profile_only_tags_work_in_standard_and_ignored_in_chat() {
    let input = "[center][big]Title[/big][/center][collapse=Bio]Secret[/collapse]";
    let std_nodes = BBCodeParser::standard().parse(input);
    assert_eq!(
        std_nodes,
        vec![
            BBCodeNode::Center(vec![BBCodeNode::Big(vec![BBCodeNode::Text(
                "Title".into()
            )])]),
            BBCodeNode::Collapse {
                title: "Bio".into(),
                children: vec![BBCodeNode::Text("Secret".into())],
            },
        ]
    );

    let chat_nodes = BBCodeParser::chat().parse(input);
    assert_eq!(chat_nodes, vec![BBCodeNode::Text(input.into())]);
}

#[test]
fn test_collapse_title_with_hr_tags() {
    let nodes = BBCodeParser::standard()
        .parse("[collapse=[hr]⊱❀⊰ Hung & Virile Feline ⊱❀⊰[hr]]Secret[/collapse]");
    assert_eq!(
        nodes,
        vec![BBCodeNode::Collapse {
            title: "⊱❀⊰ Hung & Virile Feline ⊱❀⊰".into(),
            children: vec![BBCodeNode::Text("Secret".into())],
        }]
    );
}

#[test]
fn test_collapse_title_strips_hr_case_insensitive_and_keeps_content() {
    // Uppercase [HR] and a mid-title [hr] are both stripped; inner content still parses.
    let nodes =
        BBCodeParser::standard().parse("[collapse=[HR]Alpha[hr] Beta]one [b]two[/b][/collapse]");
    assert_eq!(
        nodes,
        vec![BBCodeNode::Collapse {
            title: "Alpha Beta".into(),
            children: vec![
                BBCodeNode::Text("one ".into()),
                BBCodeNode::Bold(vec![BBCodeNode::Text("two".into())]),
            ],
        }]
    );
}

#[test]
fn closing_parameters_are_hidden_only_on_matching_tags() {
    for parser in [BBCodeParser::chat(), BBCodeParser::standard()] {
        for (input, expected) in [
            ("[b]Hi[/B=Zoë=🐾] there", "[b]Hi[/b] there"),
            ("[i][/i=Alice]Hi", "[i][/i]Hi"),
            ("[user]Bob[/USER=[user]Alice[/user]]!", "[user]Bob[/user]!"),
            (
                "[noparse][b][/noparse=Alice] https://example.com",
                "[noparse][b][/noparse] https://example.com",
            ),
        ] {
            assert_eq!(parser.parse(input), parser.parse(expected), "{input}");
        }
        assert_eq!(
            parser.parse("[b]Hi[/i=Alice][/b]"),
            vec![BBCodeNode::Bold(vec![BBCodeNode::Text(
                "Hi[/i=Alice]".into()
            )])]
        );
    }
}

#[test]
fn closing_parameters_in_previews() {
    assert_eq!(
        truncate_bbcode_safe("[eicon]wave[/eicon=Alice] more", 4).as_deref(),
        Some("[eicon]wave[/eicon=Alice]...")
    );
    assert_eq!(
        strip_bbcode_for_notification("[spoiler]hidden[/spoiler=Alice] [eicon]wave[/eicon=Bob]"),
        "██████ :wave:"
    );
}

#[test]
fn shaky_is_an_italic_parameter_with_independent_children() {
    use BBCodeNode::{Italic, Shaky, Text};
    let input = "A[i=shaky]世界[/i]!";
    for parser in [BBCodeParser::chat(), BBCodeParser::standard()] {
        let nodes = parser.parse(input);
        assert_eq!(
            nodes,
            vec![
                Text("A".into()),
                Shaky(vec![Text("世界".into())]),
                Text("!".into())
            ]
        );
        assert_eq!(plain_text_from_nodes(&nodes), "A世界!");
        assert_eq!(
            parser.parse("[i=shaky2]x[/i]"),
            vec![Italic(vec![Text("x".into())])]
        );
        assert_eq!(parser.parse("[i=shaky"), vec![Text("[i=shaky".into())]);
        assert_eq!(
            parser.with_disallowed(["i".into()]).parse(input),
            vec![Text(input.into())]
        );
    }
    assert_eq!(strip_bbcode_for_notification(input), "A世界!");
}
