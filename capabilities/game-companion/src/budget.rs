//! Small local admission budget. No network tokenizer or plaintext cache.
use tiktoken_rs::{
    o200k_base_singleton,
    tokenizer::{Tokenizer, get_tokenizer},
};
pub const TOTAL: usize = 16384;
const RESERVED: usize = 4096 + 1024;
pub const PROMPT: usize = TOTAL - RESERVED;
pub fn cost(text: &str, known: bool) -> usize {
    if known { count(text) } else { text.len() }
}
pub fn remaining(input: &str, history: usize, known: bool) -> usize {
    if known {
        return allowance(input, history);
    }
    PROMPT
        .saturating_sub(history)
        .saturating_sub(input.len())
        .min(MAX_NOTES)
}
// next answer, instructions and message wrappers
pub const MAX_NOTES: usize = 256;
pub fn count(text: &str) -> usize {
    o200k_base_singleton().encode_ordinary(text).len()
}
pub fn allowance(input: &str, history: usize) -> usize {
    TOTAL
        .saturating_sub(RESERVED + count(input))
        .saturating_sub(history)
        .min(MAX_NOTES)
}
pub fn compatible(model: &str) -> bool {
    matches!(
        get_tokenizer(model),
        Some(Tokenizer::O200kBase | Tokenizer::O200kHarmony)
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget_reserves_input_history_and_reply() {
        assert!(compatible("gpt-5.4") && !compatible("unrecognized"));
        assert_eq!(count("hello world"), 2);
        assert_eq!(allowance("hello world", TOTAL - RESERVED - 3), 1);
        assert_eq!(allowance("输入", TOTAL), 0);
    }
}
