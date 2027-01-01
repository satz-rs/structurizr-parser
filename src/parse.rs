use crate::{Document, Problem, Span, Statement, StatementKind, Word};
use std::borrow::Cow;
use winnow::{
    ModalResult, Parser,
    combinator::{alt, repeat},
    token::take_while,
};

type Result<T> = std::result::Result<T, Problem>;

/// Joins continued lines but keeps the original position at each join.
struct Row<'a> {
    text: Cow<'a, str>,
    origin: Span,
    joins: Vec<(usize, Span)>,
}

impl Row<'_> {
    fn position(&self, at: usize) -> Span {
        let (base, origin) = self
            .joins
            .iter()
            .rev()
            .find(|(i, _)| *i <= at)
            .copied()
            .unwrap_or((0, self.origin));
        let start = origin.start + at - base;
        Span {
            start,
            end: start,
            column: origin.column + self.text[base..at].chars().count(),
            line: origin.line,
        }
    }
    fn words(&self) -> Result<Vec<Word>> {
        if let Some((i, _)) = self
            .text
            .char_indices()
            .find(|(_, c)| c.is_control() && *c != '\t' || matches!(*c, '\u{fffe}' | '\u{ffff}'))
        {
            return Err(Problem::at(
                self.position(i),
                "control characters are not allowed",
            ));
        }
        let mut rest = self.text.as_ref();
        let mut words = Vec::new();
        // Advance positions once even on long lines with many Unicode tokens.
        let mut cursor = (0, self.origin);
        let mut joins = self.joins.iter().copied().peekable();
        while !rest.is_empty() {
            let start = self.text.len() - rest.len();
            let quoted = rest.starts_with('"');
            let text = token.parse_next(&mut rest).map_err(|_| {
                Problem::at(
                    self.position(start),
                    "this text is missing its closing quote",
                )
            })?;
            let end = self.text.len() - rest.len();
            if rest.chars().next().is_some_and(|c| !c.is_whitespace()) {
                return Err(Problem::at(
                    self.position(end),
                    "leave a space after a closing quote",
                ));
            }
            while let Some(join) = joins.next_if(|(at, _)| *at <= start) {
                cursor = join;
            }
            let mut span = cursor.1;
            span.start += start - cursor.0;
            span.column += self.text[cursor.0..start].chars().count();
            cursor = (start, span);
            while let Some(join) = joins.next_if(|(at, _)| *at < end) {
                cursor = join;
            }
            span.end = cursor.1.start + end - cursor.0;
            words.push(Word { span, quoted, text });
            rest = rest.trim_start();
        }
        Ok(words)
    }
}

fn token(input: &mut &str) -> ModalResult<String> {
    if !input.starts_with('"') {
        let word: &str = take_while(1.., |c: char| !c.is_whitespace()).parse_next(input)?;
        return Ok(word.to_owned());
    }
    '"'.parse_next(input)?;
    let value = repeat::<_, _, (), _, _>(
        0..,
        alt((
            "\\\"",
            take_while(1.., |c: char| c != '"' && c != '\\'),
            "\\",
        )),
    )
    .take()
    .parse_next(input)?;
    '"'.parse_next(input)?;
    Ok(value.replace("\\\"", "\""))
}

fn classify(words: &[Word], views: bool) -> Result<StatementKind> {
    let is = |i: usize, v: &str| {
        words
            .get(i)
            .is_some_and(|w| !w.quoted && w.text.eq_ignore_ascii_case(v))
    };
    let kind = if is(0, "->") || is(1, "->") {
        let i = usize::from(!is(0, "->"));
        if words.len() == i + 1 {
            return Err(Problem::at(words[i].span, "name the element after `->`"));
        }
        StatementKind::Relationship
    } else if views
        && ["systemContext", "container", "component"]
            .iter()
            .any(|v| is(0, v))
    {
        StatementKind::View
    } else if is(0, "include") || is(0, "exclude") {
        StatementKind::Reference
    } else if is(1, "=")
        || [
            "person",
            "softwareSystem",
            "container",
            "component",
            "workspace",
            "model",
            "views",
        ]
        .iter()
        .any(|v| is(0, v))
    {
        if is(1, "=") && words.len() == 2 {
            return Err(Problem::at(words[1].span, "missing declaration"));
        }
        StatementKind::Declaration
    } else {
        StatementKind::Property
    };
    Ok(kind)
}

const BRACES: &str =
    "put an opening brace at the end of a line and a closing brace on a line of its own";

fn statement(mut words: Vec<Word>, views: bool) -> Result<(Statement, Option<Span>)> {
    let open = if words.last().is_some_and(|w| !w.quoted && w.text == "{") {
        words.pop().map(|w| w.span)
    } else {
        None
    };
    let Some(first) = words.first() else {
        return Err(Problem::at(open.expect("opening brace"), BRACES));
    };
    for word in &words {
        if !word.quoted
            && let Some(i) = word.text.find(['{', '}'])
        {
            let mut span = word.span;
            span.start += i;
            span.column += word.text[..i].chars().count();
            return Err(Problem::at(span, BRACES));
        }
    }
    let mut span = first.span;
    span.end = words.last().expect("nonempty").span.end;
    Ok((
        Statement {
            kind: classify(&words, views)?,
            words,
            span,
            opens: open.is_some(),
            children: vec![],
        },
        open,
    ))
}

fn rows(source: &str) -> impl Iterator<Item = Row<'_>> {
    let mut offset = 0;
    source
        .split_inclusive('\n')
        .enumerate()
        .map(move |(index, raw)| {
            let left = raw.trim_start();
            let start = offset + raw.len() - left.len();
            let column = raw[..start - offset].chars().count() + 1;
            offset += raw.len();
            Row {
                text: Cow::Borrowed(left.trim_end()),
                origin: Span {
                    start,
                    end: start,
                    line: index + 1,
                    column,
                },
                joins: vec![],
            }
        })
}

/// Parses balanced statements without looking up element names or selecting views.
///
/// Write one statement per line. End a block opener with a separate `{` token
/// and put its closing `}` on a line of its own. A trailing backslash joins
/// the next trimmed line. The parser skips blank lines, whole lines starting
/// with `#` or `//`, and whole-line `/* … */` comments.
///
/// # Recover the original token
///
/// [`Word::text`] contains the decoded text. Slice the original UTF-8 input
/// with its byte range to recover the quotes. Columns count Unicode scalar
/// values, so a column number cannot be used as a byte offset.
///
/// ```
/// use structurizr_parser::parse;
///
/// let source = r#"reader = person "Zoë""#;
/// let document = parse(source)?;
/// let name = &document.statements[0].words[3];
/// assert_eq!(name.text, "Zoë");
/// assert_eq!(&source[name.span.start..name.span.end], r#""Zoë""#);
/// assert_eq!((name.span.line, name.span.column), (1, 17));
/// # Ok::<(), structurizr_parser::Problem>(())
/// ```
///
/// # Errors
///
/// Returns a [`Problem`] for malformed syntax, including unmatched braces,
/// unterminated strings and nesting beyond 32 blocks. A fragment such as
/// the declaration above can parse successfully. Use [`crate::validate`]
/// to require a complete workspace.
pub fn parse(source: &str) -> Result<Document> {
    let mut rows = rows(source);
    let mut comment = None;
    let mut stack: Vec<(Statement, Span)> = vec![];
    let mut statements = Vec::new();
    while let Some(mut row) = rows.next() {
        if comment.is_some() || row.text.starts_with("/*") {
            if row.text.ends_with("*/") && (comment.is_some() || row.text.len() >= 4) {
                comment = None;
            } else {
                comment.get_or_insert(row.origin);
            }
            continue;
        }
        if row.text.is_empty() || row.text.starts_with("//") || row.text.starts_with('#') {
            continue;
        }
        while row.text.ends_with('\\') {
            row.text.to_mut().pop();
            let Some(next) = rows.next() else {
                return Err(Problem::at(
                    row.position(row.text.len()),
                    "missing continued line",
                ));
            };
            row.joins.push((row.text.len(), next.origin));
            row.text.to_mut().push_str(&next.text);
        }
        let words = row.words()?;
        if words.is_empty() {
            continue;
        }
        let node = if words.len() == 1 && !words[0].quoted && words[0].text == "}" {
            let Some((mut block, _)) = stack.pop() else {
                return Err(Problem::at(row.origin, BRACES));
            };
            block.span.end = words[0].span.end;
            block
        } else {
            let (node, open) = statement(
                words,
                stack
                    .last()
                    .is_some_and(|(s, _)| s.words[0].text.eq_ignore_ascii_case("views")),
            )?;
            if let Some(open) = open {
                if stack.len() >= 32 {
                    return Err(Problem::at(open, "nesting exceeds 32 blocks"));
                }
                stack.push((node, open));
                continue;
            }
            node
        };
        if let Some((parent, _)) = stack.last_mut() {
            parent.children.push(node);
        } else {
            statements.push(node);
        }
    }
    if let Some(span) = comment {
        return Err(Problem::at(span, "this comment is never closed"));
    }
    if let Some((_, span)) = stack.last() {
        return Err(Problem::at(*span, "this block is never closed"));
    }
    Ok(Document { statements })
}
