//! English builtin rules.

mod a_vs_an;
mod comma_parenthesis_whitespace;
mod compounds;
mod consistent_apostrophes;
mod dash;
mod dialogue_punctuation;
mod double_punctuation;
mod empty_line;
mod harper_confusion;
mod long_paragraph;
mod long_sentence;
mod multiple_whitespace;
mod paragraph_opener_repeat;
mod paragraph_repeat_beginning;
mod readability;
mod repeated_words;
mod sentence_whitespace;
mod simple_replace;
mod specific_case;
mod spell_number;
mod too_often_used;
mod unpaired;
mod uppercase_sentence_start;
pub(crate) mod word_coherency;
mod word_repeat;
mod word_repeat_beginning;
mod wrong_word_in_context;

pub use a_vs_an::AVsAn;
pub(crate) use a_vs_an::{
    indefinite_article, lowercase_first_char_if_capitalized, Article, ArticleData,
};
pub use comma_parenthesis_whitespace::CommaParenthesisWhitespace;
pub use compounds::Compounds;
#[cfg(feature = "compile")]
pub(crate) use compounds::{CompoundData, PatternToken};
pub(crate) use consistent_apostrophes::apostrophe_style;
pub use consistent_apostrophes::ConsistentApostrophes;
pub use dash::Dash;
pub use dialogue_punctuation::DialoguePunctuation;
pub use double_punctuation::DoublePunctuation;
pub use empty_line::EmptyLine;
pub use harper_confusion::HarperConfusion;
pub use long_paragraph::LongParagraph;
pub use long_sentence::LongSentence;
pub use multiple_whitespace::MultipleWhitespace;
pub use paragraph_opener_repeat::ParagraphOpenerRepeat;
pub(crate) use paragraph_repeat_beginning::beginning as paragraph_beginning;
pub use paragraph_repeat_beginning::ParagraphRepeatBeginning;
pub(crate) use readability::count as readability_count;
pub use readability::Readability;
pub use repeated_words::RepeatedWords;
pub use sentence_whitespace::SentenceWhitespace;
pub use simple_replace::{MatchMode, SimpleReplace};
pub use specific_case::SpecificCase;
pub(crate) use spell_number::spell_number;
pub use too_often_used::{TooOftenUsed, WordClass};
pub use unpaired::{UnpairedBrackets, UnpairedQuotes};
pub use uppercase_sentence_start::UppercaseSentenceStart;
pub use word_coherency::WordCoherency;
pub use word_repeat::WordRepeat;
pub use word_repeat_beginning::WordRepeatBeginning;
pub use wrong_word_in_context::{Confusion, WrongWordInContext};
