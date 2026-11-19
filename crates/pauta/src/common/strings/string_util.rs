//! Port of `src/Common/Strings/StringUtil.ts` (OSMD 1.9.7). The pattern fragments OSMD
//! passes in are plain JS regular expressions that the `regex` crate reads the same way.

pub struct StringUtil;

impl StringUtil {
    /// Whether `str` contains `word_reg_ex_string` as a separate word (space or start before,
    /// space, dot or end after).
    pub fn string_contains_separated_word(str: &str, word_reg_ex_string: &str, ignore_case: bool) -> bool {
        let flags = if ignore_case { "(?i)" } else { "" };
        let pattern = format!("{flags}( |^){word_reg_ex_string}([ .]|$)");
        regex::Regex::new(&pattern).map(|re| re.is_match(str)).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separated_word() {
        assert!(StringUtil::string_contains_separated_word("D.C. al Fine", r"d\.\s?c\. al fine", true));
        assert!(StringUtil::string_contains_separated_word("To Coda", r"to\s?coda", true));
        assert!(!StringUtil::string_contains_separated_word("Codas", "coda", true));
        assert!(!StringUtil::string_contains_separated_word("Fine", "fine", false));
    }
}
