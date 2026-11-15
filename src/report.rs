//! The `verify` report: the recorded matches in, the block out.
//!
//! [`render`] answers with `None` for an empty list, so "a clean message writes
//! nothing" is a property of the return type rather than a branch the caller has
//! to remember.
//!
//! [`render_json`] is hand-written because the crate set is fixed at five and
//! `serde_json` is not one of them: five flat fields plus one integer need no
//! serializer.

use crate::config::Target;
use crate::engine::Match;

/// The tool's full name, because a hook log shows this text.
const HEADER: &str = "commit-msg-attribution-checker: attribution detected";

/// The plural is the documented form and does not spell the singular; `1 match.`
/// is chosen for grammar.
fn closing(count: usize) -> String {
    match count {
        1 => "1 match. Commit rejected.".to_owned(),
        count => format!("{count} matches. Commit rejected."),
    }
}

pub fn render(matches: &[Match]) -> Option<String> {
    if matches.is_empty() {
        return None;
    }

    // One blank line after the header and one after every stanza, which is also
    // the blank line before the closing line.
    let mut block = format!("{HEADER}\n\n");
    for found in matches {
        block.push_str(&format!("  {} ({})\n", found.id, position(found)));
        block.push_str(&format!("    {}\n", found.description));
        block.push_str(&format!("    value: {}\n", found.value));
        block.push('\n');
    }
    block.push_str(&closing(matches.len()));
    block.push('\n');
    Some(block)
}

/// The divergence from the silent human path is deliberate: an empty list is
/// `{"matches":[]}`, so a CI job can tell "the tool ran and found nothing" from
/// "the tool did not run".
///
/// No `trailer_key`: `target` already names the target a consumer branches on.
pub fn render_json(matches: &[Match]) -> String {
    let mut document = String::from("{\"matches\":[");
    for (index, found) in matches.iter().enumerate() {
        if index > 0 {
            document.push(',');
        }

        document.push_str("{\"id\":");
        push_json_string(&mut document, &found.id);
        document.push_str(",\"description\":");
        push_json_string(&mut document, &found.description);
        document.push_str(",\"target\":");
        // `Display` is the lowercase name, so this cannot disagree with the
        // config's `target` field.
        push_json_string(&mut document, &found.target.to_string());
        document.push_str(",\"value\":");
        push_json_string(&mut document, &found.value);
        document.push_str(",\"line\":");
        match found.line {
            Some(line) => document.push_str(&line.to_string()),
            None => document.push_str("null"),
        }
        document.push('}');
    }
    document.push_str("]}\n");
    document
}

/// A value can be a whole message line, so it is not restricted to what the
/// shipped patterns happen to contain: every control character below 0x20 is
/// escaped. `DEL` needs no escape in JSON and non-ASCII text may appear raw,
/// because the document is written as UTF-8.
fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // No short form, so JSON spells these as a four-digit code point.
            character if (character as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out.push('"');
}

/// A message match prints `line N` first, then the target alongside the one word
/// the target adds: the trailer key for a trailer match, and the target's own name
/// otherwise.
///
/// An identity match has no message line, so it prints the bare target and no
/// parenthesised position is invented.
fn position(found: &Match) -> String {
    let Some(line) = found.line else {
        return found.target.to_string();
    };

    let detail = match (&found.target, &found.trailer_key) {
        (Target::Trailer, Some(key)) => format!("trailer {key}"),
        _ => found.target.to_string(),
    };
    format!("line {line}, {detail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::default_patterns;
    use crate::engine;
    use crate::message::Message;
    use std::path::Path;

    fn found(
        id: &str,
        description: &str,
        target: Target,
        value: &str,
        line: Option<usize>,
        trailer_key: Option<&str>,
    ) -> Match {
        Match {
            id: id.to_owned(),
            description: description.to_owned(),
            target,
            value: value.to_owned(),
            line,
            trailer_key: trailer_key.map(str::to_owned),
        }
    }

    /// Built by hand so the test states the expected bytes instead of deriving
    /// them from the engine.
    fn example() -> Vec<Match> {
        vec![
            found(
                "co-authored-by.claude",
                "Co-authored-by trailer naming Claude",
                Target::Trailer,
                "Claude <noreply@anthropic.com>",
                Some(4),
                Some("co-authored-by"),
            ),
            found(
                "amp-thread-id",
                "Provenance link to an Amp thread",
                Target::Trailer,
                "https://ampcode.com/threads/T-019",
                Some(5),
                Some("amp-thread-id"),
            ),
        ]
    }

    #[test]
    fn the_block_is_the_documented_one() {
        let expected = "\
commit-msg-attribution-checker: attribution detected

  co-authored-by.claude (line 4, trailer co-authored-by)
    Co-authored-by trailer naming Claude
    value: Claude <noreply@anthropic.com>

  amp-thread-id (line 5, trailer amp-thread-id)
    Provenance link to an Amp thread
    value: https://ampcode.com/threads/T-019

2 matches. Commit rejected.
";

        assert_eq!(render(&example()).as_deref(), Some(expected));
    }

    #[test]
    fn the_engine_over_the_same_message_produces_that_block() {
        let message = Message::parse(
            b"Subject line\n\nBody\n\
              Co-authored-by: Claude <noreply@anthropic.com>\n\
              amp-thread-id: https://ampcode.com/threads/T-019\n",
            Path::new("COMMIT_EDITMSG"),
        )
        .expect("the fixture parses");

        let matches = engine::run(&default_patterns(), &message, None);

        assert_eq!(render(&matches), render(&example()));
    }

    #[test]
    fn a_clean_message_renders_nothing_at_all() {
        assert_eq!(render(&[]), None);
    }

    #[test]
    fn one_match_closes_with_the_singular() {
        let block = render(&example()[..1]).expect("one match reports");

        assert!(
            block.ends_with("\n\n1 match. Commit rejected.\n"),
            "{block:?}"
        );
    }

    #[test]
    fn a_subject_match_is_positioned_by_line_and_target() {
        let block = render(&[found(
            "aider.subject",
            "Aider subject prefix",
            Target::Subject,
            "aider: fix validation",
            Some(1),
            None,
        )])
        .expect("one match reports");

        assert!(
            block.contains("  aider.subject (line 1, subject)\n"),
            "{block}"
        );
    }

    #[test]
    fn a_line_match_is_positioned_by_line_and_target() {
        let block = render(&[found(
            "free-form-footer.tool",
            "Attribution footer naming a known tool or model",
            Target::Line,
            "Made with Cursor",
            Some(3),
            None,
        )])
        .expect("one match reports");

        assert!(
            block.contains("  free-form-footer.tool (line 3, line)\n"),
            "{block}"
        );
    }

    #[test]
    fn an_identity_match_prints_the_bare_target() {
        for (target, name) in [(Target::Author, "author"), (Target::Committer, "committer")] {
            let block = render(&[found(
                "aider.author-name",
                "Aider author-name decoration",
                target,
                "Aider (aider)",
                None,
                None,
            )])
            .expect("one match reports");

            assert!(
                block.contains(&format!("  aider.author-name ({name})\n")),
                "{block}"
            );
            assert!(!block.contains("line"), "{block}");
        }
    }

    #[test]
    fn the_count_matches_the_number_of_stanzas() {
        let mut matches = example();
        matches.push(found(
            "made-with",
            "Made-with trailer naming a tool",
            Target::Trailer,
            "Cursor",
            Some(6),
            Some("made-with"),
        ));

        let block = render(&matches).expect("three matches report");

        let stanzas = block
            .lines()
            .filter(|line| line.starts_with("  ") && !line.starts_with("    "))
            .count();
        assert_eq!(stanzas, 3, "{block}");
        assert!(block.ends_with("3 matches. Commit rejected.\n"), "{block}");
    }

    #[test]
    fn the_json_document_is_one_object_per_match_with_five_keys() {
        let expected = "{\"matches\":[\
            {\"id\":\"co-authored-by.claude\",\
            \"description\":\"Co-authored-by trailer naming Claude\",\
            \"target\":\"trailer\",\
            \"value\":\"Claude <noreply@anthropic.com>\",\
            \"line\":4},\
            {\"id\":\"amp-thread-id\",\
            \"description\":\"Provenance link to an Amp thread\",\
            \"target\":\"trailer\",\
            \"value\":\"https://ampcode.com/threads/T-019\",\
            \"line\":5}\
        ]}\n";

        assert_eq!(render_json(&example()), expected);
    }

    #[test]
    fn an_empty_match_list_is_a_document_that_is_not_nothing() {
        assert_eq!(render_json(&[]), "{\"matches\":[]}\n");
    }

    #[test]
    fn an_identity_match_keeps_the_line_key_and_nulls_it() {
        let document = render_json(&[
            found("a", "d", Target::Author, "A (aider)", None, None),
            found("b", "d", Target::Subject, "aider: x", Some(1), None),
        ]);

        assert!(document.contains("\"line\":null}"), "{document}");
        assert!(document.contains("\"line\":1}"), "{document}");
    }

    #[test]
    fn a_trailer_key_is_not_a_json_field() {
        let document = render_json(&example());

        assert!(!document.contains("trailer_key"), "{document}");
        assert!(
            document.contains("\"target\":\"trailer\""),
            "the target still says it is a trailer: {document}"
        );
    }

    #[test]
    fn a_string_value_is_escaped_as_json_requires() {
        let document = render_json(&[found(
            "escapes",
            "Escapes",
            Target::Line,
            "a\"b\\c\nd\re\tf\u{08}g\u{0c}h\u{01}i",
            Some(1),
            None,
        )]);

        assert!(
            document.contains("\"value\":\"a\\\"b\\\\c\\nd\\re\\tf\\bg\\fh\\u0001i\""),
            "{document}"
        );
        assert!(
            document.chars().all(|c| !c.is_control() || c == '\n'),
            "{document:?}"
        );
    }

    #[test]
    fn the_keys_of_a_user_config_are_escaped_too() {
        let document = render_json(&[found(
            "id\"with\\escapes",
            "line\nbreak",
            Target::Line,
            "v",
            None,
            None,
        )]);

        assert!(
            document.contains("\"id\":\"id\\\"with\\\\escapes\""),
            "{document}"
        );
        assert!(
            document.contains("\"description\":\"line\\nbreak\""),
            "{document}"
        );
    }

    #[test]
    fn a_non_ascii_value_is_emitted_raw() {
        let document = render_json(&[found(
            "emoji",
            "Emoji",
            Target::Line,
            "\u{1f916} Generated with Amp",
            Some(2),
            None,
        )]);

        assert!(
            document.contains("\"value\":\"\u{1f916} Generated with Amp\""),
            "{document}"
        );
    }
}
