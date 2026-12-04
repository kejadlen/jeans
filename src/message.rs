/// A commit message: the title, then the body as its own paragraph.
pub(crate) fn message(title: &str, body: Option<&str>) -> String {
    match body {
        Some(body) => format!("{title}\n\n{body}"),
        None => title.to_owned(),
    }
}

/// The trailer jeans gives the resolution tasks it creates. It marks them
/// by origin, since a finished goal or any other commit under the done node
/// can have a resolution task's shape.
pub(crate) const RESOLUTION_MARK: &str = "Jeans-Resolution: true";

/// Matches the descriptions that carry the resolution mark.
pub(crate) const RESOLUTION_REVSET: &str = r#"description(regex:"(?m)^Jeans-Resolution: true$")"#;

pub(crate) fn has_resolution_mark(description: &str) -> bool {
    description
        .lines()
        .any(|line| line.trim_end() == RESOLUTION_MARK)
}

/// MESSAGE with the resolution mark among its trailers.
pub(crate) fn with_resolution_mark(message: &str) -> String {
    let message = message.replace("\r\n", "\n");
    if has_resolution_mark(&message) {
        return message;
    }
    let mut paragraphs = paragraphs(message.trim());
    match paragraphs.as_mut_slice() {
        [_, .., last] if is_trailers(last) => {
            last.push('\n');
            last.push_str(RESOLUTION_MARK);
        }
        _ => paragraphs.push(RESOLUTION_MARK.to_owned()),
    }
    paragraphs.join("\n\n")
}

/// The finished task's description. The commit message leads and its
/// trailers stay last, so they still parse as trailers, with the task's
/// spec kept between them under a `Task:` line. A resolution mark in the
/// spec moves to the trailers, so the task stays marked.
pub fn finished_message(message: &str, spec: &str) -> String {
    let message = message.replace("\r\n", "\n");
    let spec = spec.replace("\r\n", "\n");
    let mut paragraphs = paragraphs(message.trim());
    let mut trailers = match paragraphs.as_slice() {
        [_, .., last] if is_trailers(last) => paragraphs.pop(),
        _ => None,
    };
    let spec_marked = has_resolution_mark(&spec);
    let spec: String = if spec_marked {
        spec.lines()
            .filter(|line| line.trim_end() != RESOLUTION_MARK)
            .map(|line| format!("{line}\n"))
            .collect()
    } else {
        spec
    };
    if spec_marked && !has_resolution_mark(&message) {
        trailers = Some(match trailers {
            Some(trailers) => format!("{trailers}\n{RESOLUTION_MARK}"),
            None => RESOLUTION_MARK.to_owned(),
        });
    }
    let spec = spec.trim();
    let (title, body) = spec.split_once('\n').unwrap_or((spec, ""));
    // Only blank lines go: the first body line's indentation is content.
    let body = body
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let task = if title.is_empty() {
        "Task:".to_owned()
    } else {
        format!("Task: {title}")
    };
    let mut parts = paragraphs;
    parts.push(task);
    if !body.trim().is_empty() {
        parts.push(indent(body.trim_end()));
    }
    parts.extend(trailers);
    parts.join("\n\n")
}

// Splits on runs of blank lines, which may hold whitespace.
fn paragraphs(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                pieces.push(current.join("\n"));
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        pieces.push(current.join("\n"));
    }
    pieces
}

fn is_trailers(paragraph: &str) -> bool {
    let mut lines = paragraph.lines();
    lines.next().is_some_and(is_trailer) && lines.all(|l| is_trailer(l) || is_continuation(l))
}

/// `Key: value`, where the key is letters, digits, and dashes.
fn is_trailer(line: &str) -> bool {
    let key_end = line
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(line.len());
    key_end > 0
        && line
            .get(key_end..)
            .and_then(|rest| rest.strip_prefix(": "))
            .and_then(|value| value.chars().next())
            .is_some_and(|c| !c.is_whitespace())
}

/// A wrapped trailer value: indented, then text.
fn is_continuation(line: &str) -> bool {
    let text = line.trim_start();
    text.len() < line.len() && text.chars().next().is_some_and(|c| !c.is_whitespace())
}

fn indent(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            if line.trim().is_empty() {
                "\n".to_owned()
            } else {
                format!("  {line}")
            }
        })
        .collect()
}

/// The short ID in jj's "Created new commit" line.
pub fn created_commit(stderr: &str) -> Option<&str> {
    let (_, rest) = stderr.split_once("Created new commit ")?;
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    rest.get(..end).filter(|id| !id.is_empty())
}

/// The first `len` characters of a change ID.
pub fn short(id: &str, len: usize) -> &str {
    id.char_indices()
        .nth(len)
        .and_then(|(end, _)| id.get(..end))
        .unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_puts_the_body_after_a_blank_line() {
        assert_eq!(message("T", None), "T");
        assert_eq!(message("T", Some("b")), "T\n\nb");
    }

    #[test]
    fn finished_message_keeps_trailers_last() {
        assert_eq!(
            finished_message(
                "area: do A\n\nBecause.\n\nAssisted-by: Claude\nSigned-off-by: Someone\n",
                "A\n\n- one\n- two\n\nthen three\n"
            ),
            "area: do A\n\nBecause.\n\nTask: A\n\n  - one\n  - two\n\n  then three\n\nAssisted-by: Claude\nSigned-off-by: Someone"
        );
    }

    #[test]
    fn an_empty_message_leaves_only_the_spec() {
        assert_eq!(finished_message("", "A"), "Task: A");
    }

    #[test]
    fn a_lone_paragraph_is_never_trailers() {
        assert_eq!(
            finished_message("Key: value", "A\n"),
            "Key: value\n\nTask: A"
        );
    }

    #[test]
    fn trailers_may_wrap() {
        assert_eq!(
            finished_message("do A\n\nKey: one\n  two\n\n\n", "A"),
            "do A\n\nTask: A\n\nKey: one\n  two"
        );
    }

    #[test]
    fn a_list_isnt_trailers() {
        assert_eq!(
            finished_message("do A\n\n- a list\n  wrapped", "A\n"),
            "do A\n\n- a list\n  wrapped\n\nTask: A"
        );
        assert!(!is_trailer("Key:value"));
        assert!(!is_trailer(": value"));
        assert!(!is_trailer("Key:  value"));
        assert!(!is_continuation("text"));
        assert!(!is_continuation("   "));
    }

    #[test]
    fn the_resolution_mark_joins_the_trailers() {
        assert_eq!(with_resolution_mark("T"), format!("T\n\n{RESOLUTION_MARK}"));
        assert_eq!(
            with_resolution_mark("T\n\nKey: value\n"),
            format!("T\n\nKey: value\n{RESOLUTION_MARK}")
        );
        let marked = with_resolution_mark("T");
        assert_eq!(with_resolution_mark(&marked), marked);
    }

    #[test]
    fn finished_message_keeps_the_resolution_mark() {
        let spec = with_resolution_mark("Resolve\n\nThese conflict.");
        assert_eq!(
            finished_message("resolve it\n\nAssisted-by: Claude", &spec),
            format!(
                "resolve it\n\nTask: Resolve\n\n  These conflict.\n\nAssisted-by: Claude\n{RESOLUTION_MARK}"
            )
        );
        assert_eq!(
            finished_message("resolve it", &spec),
            format!("resolve it\n\nTask: Resolve\n\n  These conflict.\n\n{RESOLUTION_MARK}")
        );
    }

    #[test]
    fn created_commit_finds_the_short_id() {
        assert_eq!(
            created_commit("Created new commit abcd 1234 (empty) T\n"),
            Some("abcd")
        );
        assert_eq!(created_commit("Created new commit abcd"), Some("abcd"));
        assert_eq!(created_commit("Created new commit  x"), None);
        assert_eq!(created_commit("nothing"), None);
    }

    #[test]
    fn short_truncates_only_long_ids() {
        assert_eq!(short("abcdefghij", 8), "abcdefgh");
        assert_eq!(short("abc", 8), "abc");
    }
}
