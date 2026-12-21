//! Flags missing or wrong punctuation around a line of dialogue. A writemorebetter rule;
//! LanguageTool has none like it.
//!
//! It reads only double-quoted speech (`“…”` or `"…"`), and only where the quotation stands as
//! a line of dialogue: at the start of a paragraph, after a finished sentence, or after a
//! dialogue tag and a comma. Quoted words inside a sentence (`the “art” of it`) are not
//! dialogue to it.

use crate::types::{Position, Sentence, Span, Suggestion};
use serde::{Deserialize, Serialize};
use std::ops::Range;

const ID: &str = "DIALOGUE_PUNCTUATION";

const TAG_COMMA: &str = "Dialogue takes a comma before its dialogue tag.";
const TAG_QUESTION: &str = "This question is missing its question mark.";
const TAG_PERIOD: &str = "Dialogue takes a comma, not a period, before its dialogue tag.";
const LINE_END: &str = "This line of dialogue is missing its end punctuation.";
const PARTICIPLE: &str = "A comma separates the dialogue tag from the action after it.";
const SENTENCE_END: &str = "This sentence is missing its end punctuation.";

/// Verbs that tag speech, in the forms a tag uses. Verbs that more often describe an action
/// (*laughed*, *smiled*, *began*) are left out: after them a period can be right.
const SPEECH_VERBS: &[&str] = &[
    "added",
    "adds",
    "admitted",
    "admits",
    "agreed",
    "agrees",
    "announced",
    "announces",
    "answered",
    "answers",
    "asked",
    "asks",
    "begged",
    "begs",
    "bellowed",
    "bellows",
    "called",
    "calls",
    "cried",
    "cries",
    "croaked",
    "croaks",
    "declared",
    "declares",
    "demanded",
    "demands",
    "exclaimed",
    "exclaims",
    "explained",
    "explains",
    "growled",
    "growls",
    "hissed",
    "hisses",
    "inquired",
    "inquires",
    "insisted",
    "insists",
    "mumbled",
    "mumbles",
    "murmured",
    "murmurs",
    "muttered",
    "mutters",
    "protested",
    "protests",
    "remarked",
    "remarks",
    "repeated",
    "repeats",
    "replied",
    "replies",
    "responded",
    "responds",
    "said",
    "says",
    "shouted",
    "shouts",
    "snapped",
    "snaps",
    "stammered",
    "stammers",
    "suggested",
    "suggests",
    "whispered",
    "whispers",
    "yelled",
    "yells",
];

/// Speech verbs whose line is a question.
const QUESTION_VERBS: &[&str] = &["asked", "asks", "inquired", "inquires"];

/// Speech verbs that also make a whole sentence of action, so a period before a capitalized one
/// can be right: `“It’s over.” She cried.`, `“We should go.” Nobody answered.`
const ACTION_VERBS: &[&str] = &[
    "agreed",
    "agrees",
    "answered",
    "answers",
    "begged",
    "begs",
    "called",
    "calls",
    "cried",
    "cries",
    "growled",
    "growls",
    "hissed",
    "hisses",
    "protested",
    "protests",
    "snapped",
    "snaps",
];

/// Speech verbs that take an `-ing` object: `He suggested going out`.
const GERUND_VERBS: &[&str] = &["admitted", "admits", "suggested", "suggests"];

const SUBJECT_PRONOUNS: &[&str] = &["i", "he", "she", "they", "we", "you", "it"];

const DETERMINERS: &[&str] = &[
    "the", "a", "an", "my", "your", "his", "her", "our", "their", "another", "one",
];

/// Adverbs without `-ly` that stand between a tag's subject and its verb.
const ADVERBS: &[&str] = &[
    "then", "just", "only", "also", "once", "again", "almost", "even", "still",
];

/// Words after the verb that make the quotation or the verb part of another clause:
/// `“Love” she said was enough`, `“Go.” Tom said it twice`.
const NOT_A_TAG: &[&str] = &[
    "it",
    "nothing",
    "something",
    "that",
    "this",
    "so",
    "is",
    "was",
    "are",
    "were",
    "has",
    "had",
];

/// Words that end in `-ing` but don't open a participle phrase.
const NOT_PARTICIPLES: &[&str] = &[
    "during",
    "nothing",
    "something",
    "anything",
    "everything",
    "morning",
    "evening",
    "according",
    "regarding",
    "concerning",
    "darling",
];

/// Abbreviations whose period stays when a comma follows it.
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "jr", "sr", "st", "inc", "ltd", "co", "etc",
];

/// Titles before a name, whose period ends no sentence.
const NAME_TITLES: &[&str] = &[
    "Mr", "Mrs", "Ms", "Dr", "St", "Prof", "Capt", "Sgt", "Lt", "Col", "Gen",
];

/// Words a title leaves in lowercase.
const SMALL_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "of", "in", "on", "at", "to", "for", "from", "with",
];

/// Flags dialogue whose punctuation is missing or wrong, e.g. `"We saw it"` or
/// `"That one is a pup" said Marguerite`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DialoguePunctuation;

/// A problem in one line of text, as byte offsets into it.
struct Finding {
    span: Range<usize>,
    message: &'static str,
    replacement: String,
}

/// A word of a line, as byte offsets into it.
#[derive(Debug, Clone, Copy)]
struct Word<'a> {
    text: &'a str,
    start: usize,
    end: usize,
}

impl Word<'_> {
    fn is(&self, list: &[&str]) -> bool {
        list.contains(&self.text.to_lowercase().as_str())
    }

    fn is_capitalized(&self) -> bool {
        self.text.starts_with(char::is_uppercase)
    }
}

/// A dialogue tag after a quotation.
struct Tag<'a> {
    first: Word<'a>,
    verb: Word<'a>,
    /// The tag's last word: the verb, or the subject when it follows the verb.
    last: Word<'a>,
    /// The word after the tag, when only a space separates them.
    next: Option<Word<'a>>,
    /// Whether the subject after the verb starts with a determiner, so `next` may belong to it.
    open_subject: bool,
}

impl DialoguePunctuation {
    pub(crate) fn new() -> Self {
        DialoguePunctuation
    }

    /// The rule identifier.
    pub fn id(&self) -> &str {
        ID
    }

    /// Checks the sentences of one paragraph, which follow the sentence `previous`, and returns
    /// the suggestions.
    pub fn check_with_previous(
        &self,
        sentences: &[Sentence],
        previous: Option<&Sentence>,
    ) -> Vec<Suggestion> {
        let Some(first) = sentences.first() else {
            return Vec::new();
        };
        // A line with no end punctuation doesn't end its sentence, so `previous` may hold the
        // start of this paragraph's first line.
        let line_start = previous
            .and_then(|x| x.text().rsplit_once('\n'))
            .map_or("", |(_, rest)| rest);
        let mut text = line_start.to_owned();
        text.extend(sentences.iter().map(|x| x.text()));
        let base = first.span().start();
        let position = |byte: usize| Position {
            byte: base.byte + byte - line_start.len(),
            char: base.char + text[line_start.len()..byte].chars().count(),
        };
        // A quotation that runs over a line break inside a paragraph leaves both lines
        // unbalanced, and unbalanced lines are skipped.
        let mut suggestions = Vec::new();
        let mut offset = 0;
        for line in text.split_inclusive(['\n', '\r', '\u{2028}', '\u{2029}']) {
            for x in check_line(line) {
                if offset + x.span.start < line_start.len() {
                    continue;
                }
                suggestions.push(Suggestion::new(
                    format!("BUILTIN/{}", ID),
                    x.message.to_owned(),
                    Span::from_positions(
                        position(offset + x.span.start),
                        position(offset + x.span.end),
                    ),
                    vec![x.replacement],
                ));
            }
            offset += line.len();
        }
        suggestions
    }
}

fn check_line(line: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let Some(quotes) = quotations(line) else {
        return findings;
    };
    let text_end = line.trim_end().len();
    let mut after_tag = false;

    for quote in &quotes {
        let inner = &line[quote.start..quote.end];
        // The closing mark, `”` or `"`.
        let mark = line[quote.end..].chars().next().unwrap_or('"');
        let close = quote.end + mark.len_utf8();
        let is_line = is_dialogue_position(line, quote.start, after_tag);
        let tag = parse_tag(line, close);
        after_tag |= tag.is_some();
        if !is_line {
            continue;
        }

        let unpunctuated = inner.ends_with(char::is_alphanumeric);
        if let Some(tag) = &tag {
            if unpunctuated {
                // In `“Tom” she asked, “is it far?”` the question ends later.
                let (message, point) =
                    if tag.verb.is(QUESTION_VERBS) && !speech_goes_on(&line[tag.last.end..]) {
                        (TAG_QUESTION, '?')
                    } else {
                        (TAG_COMMA, ',')
                    };
                let (end, tail) = lowercase_tag(line, close, tag);
                findings.push(Finding {
                    span: quote.end..end,
                    message,
                    replacement: format!("{point}{mark}{tail}"),
                });
            } else if ends_with_period(inner) {
                findings.extend(period_before_tag(line, quote.end - 1, close, mark, tag));
            }
            if let Some(next) = tag
                .next
                .filter(|x| !tag.open_subject && !tag.verb.is(GERUND_VERBS) && is_participle(x))
            {
                debug_assert!(next.start > tag.last.end);
                findings.push(Finding {
                    span: tag.last.start..tag.last.end,
                    message: PARTICIPLE,
                    replacement: format!("{},", tag.last.text),
                });
            }
            if tag.last.end == text_end {
                findings.push(Finding {
                    span: tag.last.start..tag.last.end,
                    message: SENTENCE_END,
                    replacement: format!("{}.", tag.last.text),
                });
            }
        } else if unpunctuated {
            let ends_line = close >= text_end && !is_title(inner);
            let next_sentence = words(line, close)
                .next()
                .is_some_and(|x| x.start > close && matches!(x.text, "He" | "She" | "They" | "We"));
            if ends_line || next_sentence {
                findings.push(Finding {
                    span: quote.end..close,
                    message: LINE_END,
                    replacement: format!(".{mark}"),
                });
            }
        }
    }
    findings
}

/// The text between each pair of double quotes, without the marks. `None` when the marks don't
/// pair up, since a wrong guess would read narration as speech.
fn quotations(line: &str) -> Option<Vec<Range<usize>>> {
    let mut quotes = Vec::new();
    let mut open: Option<(usize, char)> = None;
    let mut previous = None;
    for (i, c) in line.char_indices() {
        let next = line[i + c.len_utf8()..].chars().next();
        let after_space = previous.map_or(true, |x: char| {
            x.is_whitespace() || matches!(x, '\u{2014}' | '\u{2013}' | '-' | '(' | '[')
        });
        let before_space = next.map_or(true, char::is_whitespace);
        match (c, open) {
            ('\u{201c}', None) => open = Some((i + c.len_utf8(), c)),
            ('"', None) if after_space && !before_space => open = Some((i + 1, c)),
            ('\u{201d}', Some((start, '\u{201c}'))) => {
                quotes.push(start..i);
                open = None;
            }
            // A straight mark that looks like an opening one can't close the quotation.
            ('"', Some((start, '"'))) if !after_space || before_space => {
                quotes.push(start..i);
                open = None;
            }
            ('\u{201c}' | '\u{201d}' | '"', _) => return None,
            _ => {}
        }
        previous = Some(c);
    }
    // Curly speech may go on in the next paragraph; a lone straight mark may be either half.
    match open {
        Some((_, '"')) => None,
        _ => Some(quotes),
    }
}

/// Whether the quotation whose text starts at `start` opens a line of dialogue.
fn is_dialogue_position(line: &str, start: usize, after_tag: bool) -> bool {
    let mark = line[..start].chars().next_back().map_or(0, char::len_utf8);
    let before = line[..start - mark].trim_end();
    let last_word = before.split_whitespace().next_back().unwrap_or_default();
    match before.chars().next_back() {
        // A nickname: `Dr. “Bones” Hale said`.
        Some('.') if NAME_TITLES.contains(&last_word.trim_end_matches('.')) => false,
        None | Some('.' | '!' | '?' | '\u{2026}' | '"' | '\u{201d}') => true,
        // `She said, “…”`, or speech that goes on after a tag: `“No,” she said, “…”`.
        Some(',') => after_tag || SPEECH_VERBS.contains(&last_word.trim_end_matches(',')),
        _ => false,
    }
}

/// The words from byte `from` on, up to the first character that is neither part of a word nor
/// a space. The period of a title (`Mr.`) is part of its word.
fn words(line: &str, from: usize) -> impl Iterator<Item = Word<'_>> {
    let mut at = from;
    std::iter::from_fn(move || {
        let rest = &line[at..];
        let start = at + rest.len() - rest.trim_start_matches([' ', '\t', '\u{a0}']).len();
        let word = &line[start..];
        let mut len = word
            .find(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '\u{2019}' | '-'))
            .unwrap_or(word.len());
        if len == 0 || (at != from && start == at) {
            return None;
        }
        if NAME_TITLES.contains(&&word[..len]) && word[len..].starts_with('.') {
            len += 1;
        }
        at = start + len;
        Some(Word {
            text: &line[start..at],
            start,
            end: at,
        })
    })
}

/// Reads a dialogue tag at byte `from`, right after a closing quote: `she finally said`,
/// `Marguerite asked`, `the old man said`, `said Marguerite`.
fn parse_tag(line: &str, from: usize) -> Option<Tag<'_>> {
    let words: Vec<Word> = words(line, from).take(9).collect();
    let first = *words.first()?;
    if first.start == from {
        return None;
    }

    if !first.is_capitalized() && first.is(SPEECH_VERBS) {
        let subject = words.get(1)?;
        let determiner = subject.is(DETERMINERS);
        let last = if determiner {
            *words.get(2)?
        } else if matches!(subject.text, "I" | "he" | "she" | "they" | "we") {
            *subject
        } else if subject.is_capitalized() {
            *words[1..]
                .iter()
                .take_while(|x| x.is_capitalized())
                .last()?
        } else {
            return None;
        };
        return Some(Tag {
            first,
            verb: first,
            last,
            next: words.iter().find(|x| x.start > last.start).copied(),
            open_subject: determiner,
        });
    }

    let subject = if first.is(SUBJECT_PRONOUNS) {
        1..=1
    } else if first.is(DETERMINERS) {
        2..=4
    } else if first.is_capitalized() {
        1..=words
            .iter()
            .take_while(|x| x.is_capitalized())
            .count()
            .min(3)
    } else {
        return None;
    };
    let is_adverb = |x: &Word| x.text.ends_with("ly") || x.is(ADVERBS);
    let (i, verb) = subject.into_iter().find_map(|len| {
        let adverbs = words
            .iter()
            .skip(len)
            .take(2)
            .take_while(|x| is_adverb(x))
            .count();
        let verb = words.get(len + adverbs)?;
        // `The next words were hissed` has its own verb.
        if !first.is(SUBJECT_PRONOUNS) && words[..len].iter().any(|x| x.is(NOT_A_TAG)) {
            return None;
        }
        (!verb.is_capitalized() && verb.is(SPEECH_VERBS)).then_some((len + adverbs, *verb))
    })?;
    let next = words.get(i + 1).copied();
    if next.is_some_and(|x| {
        x.is(NOT_A_TAG)
            // `“Red” they called him`: a name, not speech.
            || (verb.text.starts_with("call") && !is_participle(&x) && !x.text.ends_with("ly"))
    }) {
        return None;
    }
    Some(Tag {
        first,
        verb,
        last: verb,
        next,
        open_subject: false,
    })
}

/// `“It is her river.” explained Tom`: the period at byte `period` should be a comma. A
/// capitalized tag may be a sentence of its own (`“Go.” Tom said nothing`), so it is flagged
/// only when it is a whole one and its verb isn't one of action.
fn period_before_tag(
    line: &str,
    period: usize,
    close: usize,
    mark: char,
    tag: &Tag,
) -> Option<Finding> {
    let ends_sentence = matches!(
        line[tag.last.end..].trim_end().chars().next(),
        None | Some('.')
    );
    if tag.first.is_capitalized() && (!ends_sentence || tag.verb.is(ACTION_VERBS)) {
        return None;
    }
    let (end, tail) = lowercase_tag(line, close, tag);
    Some(Finding {
        span: period..end,
        message: TAG_PERIOD,
        replacement: format!(",{mark}{tail}"),
    })
}

/// The end of the replaced text and what follows the closing mark in it: a tag that starts with a
/// capitalized pronoun or determiner is lowercased along with the fix.
fn lowercase_tag(line: &str, close: usize, tag: &Tag) -> (usize, String) {
    let lowercase = tag.first.is_capitalized()
        && tag.first.text != "I"
        && (tag.first.is(SUBJECT_PRONOUNS) || tag.first.is(DETERMINERS));
    if lowercase {
        (
            tag.first.end,
            format!(
                "{}{}",
                &line[close..tag.first.start],
                tag.first.text.to_lowercase()
            ),
        )
    } else {
        (close, String::new())
    }
}

/// Whether the text after a tag is a comma and more speech.
fn speech_goes_on(rest: &str) -> bool {
    rest.strip_prefix(',')
        .is_some_and(|x| x.trim_start().starts_with(['"', '\u{201c}']))
}

/// Whether speech ends in a full stop that a comma can replace: not an ellipsis, nor the period
/// of an abbreviation.
fn ends_with_period(inner: &str) -> bool {
    inner.strip_suffix('.').is_some_and(|rest| {
        let word = rest
            .rsplit(|c: char| c.is_whitespace())
            .next()
            .unwrap_or_default();
        rest.ends_with(char::is_alphanumeric)
            && !word.contains('.')
            && !ABBREVIATIONS.contains(&word.to_lowercase().as_str())
    })
}

fn is_participle(word: &Word) -> bool {
    word.text.len() > 5
        && word.text.ends_with("ing")
        && !word.is_capitalized()
        && !word.is(NOT_PARTICIPLES)
}

/// Whether quoted text on a line of its own looks like a title or a sign, not speech: three or
/// more words, all capitalized but the small ones.
fn is_title(inner: &str) -> bool {
    inner.split_whitespace().count() > 2
        && inner
            .split_whitespace()
            .all(|x| x.starts_with(char::is_uppercase) || SMALL_WORDS.contains(&x))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `line` with every finding applied, for the straight form and the curly one.
    fn fixed(line: &str) -> String {
        let mut out = line.to_owned();
        for x in check_line(line).into_iter().rev() {
            out.replace_range(x.span, &x.replacement);
        }
        out
    }

    fn curly(text: &str) -> String {
        let mut open = false;
        text.replace('\'', "\u{2019}")
            .chars()
            .map(|c| match c {
                '"' => {
                    open = !open;
                    if open {
                        '\u{201c}'
                    } else {
                        '\u{201d}'
                    }
                }
                c => c,
            })
            .collect()
    }

    fn assert_fix(line: &str, expected: &str) {
        assert_eq!(fixed(line), expected);
        assert_eq!(fixed(&curly(line)), curly(expected));
    }

    fn assert_clean(line: &str) {
        assert_fix(line, line);
    }

    #[test]
    fn a_tag_needs_a_comma_before_it() {
        assert_fix(
            r#""River otter" she said at last."#,
            r#""River otter," she said at last."#,
        );
        assert_fix(
            r#""Him. That one is a pup" said Marguerite."#,
            r#""Him. That one is a pup," said Marguerite."#,
        );
        assert_fix(
            r#""It's late" the old man said."#,
            r#""It's late," the old man said."#,
        );
        assert_fix(r#""Is it far" she asked."#, r#""Is it far?" she asked."#);
        assert_fix(
            r#""No," she said, "not yet" he said."#,
            r#""No," she said, "not yet," he said."#,
        );
    }

    #[test]
    fn a_capitalized_tag_is_lowercased_with_the_fix() {
        assert_fix(r#""It's fine" She said."#, r#""It's fine," she said."#);
        assert_fix(
            r#""Is it far" The old man asked."#,
            r#""Is it far?" the old man asked."#,
        );
    }

    #[test]
    fn a_question_that_goes_on_after_its_tag_takes_a_comma() {
        assert_fix(
            r#""Tom" she asked, "is it far?""#,
            r#""Tom," she asked, "is it far?""#,
        );
    }

    #[test]
    fn tags_with_it_and_titles() {
        assert_fix(r#""Follow me" it said."#, r#""Follow me," it said."#);
        assert_fix(r#""I know" Mr. Hale said."#, r#""I know," Mr. Hale said."#);
        assert_fix(r#""I know," said Mr. Hale"#, r#""I know," said Mr. Hale."#);
        assert_clean(r#"Dr. "Bones" Hale said nothing."#);
        assert_clean(r#"Dr. "Bones" Hale said hello."#);
    }

    #[test]
    fn a_tag_needs_no_period_before_it() {
        assert_fix(
            r#""It's her river." explained Tom."#,
            r#""It's her river," explained Tom."#,
        );
        assert_fix(r#""It's fine." She said."#, r#""It's fine," she said."#);
        assert_fix(r#""It's fine." I said."#, r#""It's fine," I said."#);
        // These verbs may be action, not a tag.
        assert_clean(r#""It's over." She cried."#);
        assert_clean(r#""We should go." Nobody answered."#);
        // A capitalized sentence that goes on may be narration.
        assert_clean(r#""It's fine." Tom said nothing."#);
        assert_clean(r#""It's fine." The next words were almost whispered."#);
        assert_clean(r#""It's fine." He said, "Let's go.""#);
        assert_clean(r#""I moved to the U.S." he said."#);
        assert_clean(r#""Well..." he said."#);
    }

    #[test]
    fn a_line_needs_end_punctuation() {
        assert_fix(r#""We saw it first""#, r#""We saw it first.""#);
        assert_fix(
            "\"The otter must be cold\" \n",
            "\"The otter must be cold.\" \n",
        );
        assert_fix(r#"Tom said, "Come here""#, r#"Tom said, "Come here.""#);
        assert_fix(
            r#""I know" She walked away."#,
            r#""I know." She walked away."#,
        );
        assert_fix(
            r#""Where does it sleep?" Marguerite asked"#,
            r#""Where does it sleep?" Marguerite asked."#,
        );
    }

    #[test]
    fn a_participle_after_a_tag_needs_a_comma() {
        assert_fix(
            r#""Look," Tom murmured nodding at it."#,
            r#""Look," Tom murmured, nodding at it."#,
        );
        assert_fix(
            r#""Time to leave" said Marguerite standing up."#,
            r#""Time to leave," said Marguerite, standing up."#,
        );
        assert_fix(
            r#""Good night" Marguerite called yawning."#,
            r#""Good night," Marguerite called, yawning."#,
        );
        // The participle says which man, so it takes no comma.
        assert_clean(r#""Look," said the man standing by the door."#);
        assert_clean(r#""Look," she said during dinner."#);
        // The `-ing` word is what he suggested.
        assert_clean(r#""I'm hungry." He suggested going out."#);
    }

    #[test]
    fn correct_dialogue_is_clean() {
        assert_clean(r#""Are you sure?" she asked."#);
        assert_clean(r#""Close—" Tom said."#);
        assert_clean(r#""Close--" Tom said."#);
        assert_clean("\"Close\u{2026}\" Tom said.");
        assert_clean(r#""It's a long way. And it's cold.""#);
        assert_clean(r#""No," she said, "not yet.""#);
        assert_clean(r#""Stop!" She ran."#);
        assert_clean(r#""He didn't say, 'Wait, it's cold—come back,'" she said."#);
    }

    #[test]
    fn quoted_words_are_not_dialogue() {
        assert_clean(r#"He called it "art""#);
        assert_clean(r#"The "art" she said was hers hung there."#);
        assert_clean(r#""Biscuit" was her name."#);
        assert_clean(r#""Red" they called him."#);
        assert_clean(r#""Love" she said was enough."#);
        assert_clean(r#""The Old Man and the Sea""#);
        assert_clean(r#"He owned three things: a cup, a knife, a "sword""#);
    }

    #[test]
    fn unbalanced_quotes_are_skipped() {
        assert!(check_line(r#"tired" said Tom "no"#).is_empty());
        assert!(check_line(r#"He was 6'2" tall "maybe" she said."#).is_empty());
        assert!(check_line("\u{201c}Speech goes on in the next paragraph").is_empty());
    }
}
