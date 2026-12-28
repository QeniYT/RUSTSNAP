use crate::config::{ListMode, MatchKind, RuleFlags, WindowRule};
use crate::window_probe::WindowProbe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectivePolicy {
    pub allow_move: bool,
    pub allow_resize: bool,
    pub allow_snap: bool,
    pub allow_wheel: bool,
    pub allow_kill: bool,
    pub allow_pause: bool,
    pub treat_mdi_as_normal: bool,
    pub matched_rule_index: Option<usize>,
}

#[derive(Clone, Debug)]
struct CompiledRule {
    source: WindowRule,
    valid: bool,
    process: Option<CompiledPattern>,
    title: Option<CompiledPattern>,
    class_name: Option<CompiledPattern>,
}

#[derive(Clone, Debug)]
enum CompiledPattern {
    Exact(String),
    Contains(String),
    Glob(String),
    Regex(RegexPattern),
}

impl CompiledPattern {
    fn new(pattern: &str, kind: MatchKind) -> Option<Self> {
        Some(match kind {
            MatchKind::Exact => Self::Exact(pattern.to_lowercase()),
            MatchKind::Contains => Self::Contains(pattern.to_lowercase()),
            MatchKind::Glob => Self::Glob(pattern.to_lowercase()),
            MatchKind::Regex => Self::Regex(RegexPattern::compile(pattern)?),
        })
    }

    fn matches(&self, value: &str) -> bool {
        let value = value.to_lowercase();
        match self {
            Self::Exact(pattern) => &value == pattern,
            Self::Contains(pattern) => value.contains(pattern),
            Self::Glob(pattern) => glob_matches(pattern, &value),
            Self::Regex(pattern) => pattern.matches(&value),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RuleMatcher {
    mode: ListMode,
    rules: Vec<CompiledRule>,
}

impl RuleMatcher {
    pub fn new(mode: ListMode, rules: &[WindowRule]) -> Self {
        let rules = rules
            .iter()
            .map(|source| CompiledRule {
                valid: Self::valid_rule(source),
                process: source
                    .process_pattern
                    .as_deref()
                    .filter(|value| !value.is_empty())
                    .and_then(|value| CompiledPattern::new(value, source.match_kind)),
                title: source
                    .title_pattern
                    .as_deref()
                    .filter(|value| !value.is_empty())
                    .and_then(|value| CompiledPattern::new(value, source.match_kind)),
                class_name: source
                    .class_pattern
                    .as_deref()
                    .filter(|value| !value.is_empty())
                    .and_then(|value| CompiledPattern::new(value, source.match_kind)),
                source: source.clone(),
            })
            .collect();
        Self { mode, rules }
    }

    pub fn evaluate(&self, probe: &WindowProbe) -> EffectivePolicy {
        if probe.identity_failed {
            return EffectivePolicy {
                allow_move: false,
                allow_resize: false,
                allow_snap: false,
                allow_wheel: false,
                allow_kill: false,
                allow_pause: false,
                treat_mdi_as_normal: false,
                matched_rule_index: None,
            };
        }
        let mut matched = Vec::new();
        for (index, rule) in self.rules.iter().enumerate() {
            if rule.source.enabled && rule.valid && rule_matches(rule, probe) {
                matched.push((index, &rule.source.flags));
            }
        }
        let built_in_protected = is_protected_process(&probe.process_name);
        let any = |get: fn(&RuleFlags) -> bool| matched.iter().any(|(_, flags)| get(flags));
        let any_grant = |get: fn(&RuleFlags) -> bool| matched.iter().any(|(_, flags)| get(flags));
        let matched_any = !matched.is_empty();
        let allowed = |get: fn(&RuleFlags) -> bool| match self.mode {
            ListMode::Blacklist => !any(get),
            ListMode::Whitelist => any_grant(get),
        };
        let allow_kill_pause = !built_in_protected
            && !any(|flags| flags.protect_kill_pause)
            && match self.mode {
                ListMode::Blacklist => true,
                ListMode::Whitelist => matched_any,
            };
        EffectivePolicy {
            allow_move: allowed(|flags| flags.block_move),
            allow_resize: allowed(|flags| flags.block_resize),
            allow_snap: allowed(|flags| flags.block_snap),
            allow_wheel: allowed(|flags| flags.block_wheel),
            allow_kill: allow_kill_pause,
            allow_pause: allow_kill_pause,
            treat_mdi_as_normal: any(|flags| flags.treat_mdi_as_normal),
            matched_rule_index: matched.first().map(|(index, _)| *index),
        }
    }

    pub fn valid_rule(rule: &WindowRule) -> bool {
        let patterns = [
            &rule.process_pattern,
            &rule.title_pattern,
            &rule.class_pattern,
        ];
        patterns
            .iter()
            .any(|pattern| pattern.as_deref().is_some_and(|p| !p.is_empty()))
            && patterns
                .iter()
                .filter_map(|pattern| pattern.as_deref())
                .filter(|pattern| !pattern.is_empty())
                .all(|pattern| CompiledPattern::new(pattern, rule.match_kind).is_some())
    }
}

pub fn evaluate_rules(
    probe: &WindowProbe,
    mode: ListMode,
    rules: &[WindowRule],
) -> EffectivePolicy {
    RuleMatcher::new(mode, rules).evaluate(probe)
}

fn rule_matches(rule: &CompiledRule, probe: &WindowProbe) -> bool {
    if rule.process.is_none() && rule.title.is_none() && rule.class_name.is_none() {
        return false;
    }
    rule.process
        .as_ref()
        .is_none_or(|pattern| pattern.matches(&probe.process_name))
        && rule
            .title
            .as_ref()
            .is_none_or(|pattern| pattern.matches(&probe.title))
        && rule
            .class_name
            .as_ref()
            .is_none_or(|pattern| pattern.matches(&probe.class_name))
}

pub fn is_protected_process(exe_name: &str) -> bool {
    let basename = exe_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_name)
        .to_ascii_lowercase();
    matches!(
        basename.as_str(),
        "dwm.exe"
            | "csrss.exe"
            | "winlogon.exe"
            | "lsass.exe"
            | "services.exe"
            | "smss.exe"
            | "explorer.exe"
            | "taskmgr.exe"
            | "rustsnap.exe"
    )
}

fn glob_matches(pattern: &str, value: &str) -> bool {
    let pattern = pattern.chars().collect::<Vec<_>>();
    let value = value.chars().collect::<Vec<_>>();
    let (mut p, mut v) = (0, 0);
    let mut star = None;
    let mut retry_value = 0;
    while v < value.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == value[v]) {
            p += 1;
            v += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            p += 1;
            retry_value = v;
        } else if let Some(star_index) = star {
            p = star_index + 1;
            retry_value += 1;
            v = retry_value;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|character| *character == '*')
}

#[derive(Clone, Debug)]
struct RegexPattern {
    anchored_start: bool,
    anchored_end: bool,
    tokens: Vec<RegexToken>,
}

#[derive(Clone, Debug)]
struct RegexToken {
    atom: RegexAtom,
    quantifier: Quantifier,
}

#[derive(Clone, Debug)]
enum RegexAtom {
    Literal(char),
    Any,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
        predicates: Vec<(CharPredicate, bool)>,
    },
    Boundary {
        negated: bool,
    },
}

#[derive(Clone, Copy, Debug)]
enum CharPredicate {
    Digit,
    Word,
    Space,
}

impl CharPredicate {
    fn matches(self, value: char) -> bool {
        match self {
            Self::Digit => value.is_ascii_digit(),
            Self::Word => value.is_alphanumeric() || value == '_',
            Self::Space => value.is_whitespace(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ClassPart {
    Literal(char),
    Predicate(CharPredicate, bool),
}

#[derive(Clone, Copy, Debug)]
enum ParsedEscape {
    Literal(char),
    Predicate(CharPredicate, bool),
    Boundary(bool),
}

#[derive(Clone, Copy, Debug)]
enum Quantifier {
    One,
    Optional,
    ZeroOrMore,
    OneOrMore,
}

fn lower_char(value: char) -> char {
    value.to_lowercase().next().unwrap_or(value)
}

/// Parse the character after a backslash. Unsupported alphabetic escapes and
/// backreferences are rejected instead of silently becoming literals.
fn parse_escape(chars: &[char], index: usize) -> Option<(ParsedEscape, usize)> {
    let value = *chars.get(index)?;
    let next = index + 1;
    Some(match value {
        'd' => (ParsedEscape::Predicate(CharPredicate::Digit, false), next),
        'D' => (ParsedEscape::Predicate(CharPredicate::Digit, true), next),
        'w' => (ParsedEscape::Predicate(CharPredicate::Word, false), next),
        'W' => (ParsedEscape::Predicate(CharPredicate::Word, true), next),
        's' => (ParsedEscape::Predicate(CharPredicate::Space, false), next),
        'S' => (ParsedEscape::Predicate(CharPredicate::Space, true), next),
        'b' => (ParsedEscape::Boundary(false), next),
        'B' => (ParsedEscape::Boundary(true), next),
        'n' => (ParsedEscape::Literal('\n'), next),
        'r' => (ParsedEscape::Literal('\r'), next),
        't' => (ParsedEscape::Literal('\t'), next),
        '0' => (ParsedEscape::Literal('\0'), next),
        'x' => {
            let high = *chars.get(next)?;
            let low = *chars.get(next + 1)?;
            let code = u32::from_str_radix(&format!("{high}{low}"), 16).ok()?;
            let value = char::from_u32(code)?;
            (ParsedEscape::Literal(lower_char(value)), next + 2)
        }
        value if !value.is_ascii_alphanumeric() => (ParsedEscape::Literal(lower_char(value)), next),
        _ => return None,
    })
}

fn parse_class_part(chars: &[char], index: usize) -> Option<(ClassPart, usize)> {
    if chars.get(index) == Some(&'\\') {
        let (escaped, next) = parse_escape(chars, index + 1)?;
        match escaped {
            ParsedEscape::Literal(value) => Some((ClassPart::Literal(value), next)),
            ParsedEscape::Predicate(predicate, negated) => {
                Some((ClassPart::Predicate(predicate, negated), next))
            }
            ParsedEscape::Boundary(_) => None,
        }
    } else {
        Some((
            ClassPart::Literal(lower_char(*chars.get(index)?)),
            index + 1,
        ))
    }
}

fn parse_class(chars: &[char], start: usize) -> Option<(RegexAtom, usize)> {
    let mut index = start + 1;
    let negated = chars.get(index) == Some(&'^');
    if negated {
        index += 1;
    }
    let mut ranges = Vec::new();
    let mut predicates = Vec::new();
    while index < chars.len() && chars[index] != ']' {
        let (part, next) = parse_class_part(chars, index)?;
        match part {
            ClassPart::Literal(value) => {
                if chars.get(next) == Some(&'-')
                    && chars.get(next + 1).is_some_and(|next| *next != ']')
                {
                    let (end_part, after_end) = parse_class_part(chars, next + 1)?;
                    let ClassPart::Literal(end) = end_part else {
                        return None;
                    };
                    ranges.push((value.min(end), value.max(end)));
                    index = after_end;
                } else {
                    ranges.push((value, value));
                    index = next;
                }
            }
            ClassPart::Predicate(predicate, predicate_negated) => {
                predicates.push((predicate, predicate_negated));
                index = next;
            }
        }
    }
    if chars.get(index) != Some(&']') || (ranges.is_empty() && predicates.is_empty()) {
        return None;
    }
    Some((
        RegexAtom::Class {
            negated,
            ranges,
            predicates,
        },
        index + 1,
    ))
}

impl RegexPattern {
    fn compile(pattern: &str) -> Option<Self> {
        let mut chars = pattern.chars().collect::<Vec<_>>();
        let anchored_start = chars.first() == Some(&'^');
        if anchored_start {
            chars.remove(0);
        }
        let anchored_end = if chars.last() == Some(&'$') && !chars.is_empty() {
            let mut backslashes = 0usize;
            for ch in chars[..chars.len() - 1].iter().rev() {
                if *ch == '\\' {
                    backslashes += 1;
                } else {
                    break;
                }
            }
            backslashes % 2 == 0
        } else {
            false
        };
        if anchored_end {
            chars.pop();
        }
        let mut tokens = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            let atom = match chars[index] {
                '\\' => {
                    index += 1;
                    let (escaped, next) = parse_escape(&chars, index)?;
                    index = next;
                    match escaped {
                        ParsedEscape::Literal(value) => RegexAtom::Literal(value),
                        ParsedEscape::Predicate(predicate, negated) => RegexAtom::Class {
                            negated: false,
                            ranges: Vec::new(),
                            predicates: vec![(predicate, negated)],
                        },
                        ParsedEscape::Boundary(negated) => RegexAtom::Boundary { negated },
                    }
                }
                '.' => {
                    index += 1;
                    RegexAtom::Any
                }
                '[' => {
                    let (atom, next) = parse_class(&chars, index)?;
                    index = next;
                    atom
                }
                '^' | '$' | '*' | '+' | '?' | '(' | ')' | '|' | '{' | '}' => return None,
                value => {
                    index += 1;
                    RegexAtom::Literal(lower_char(value))
                }
            };
            let is_boundary = matches!(atom, RegexAtom::Boundary { .. });
            let quantifier = match chars.get(index) {
                Some('*') => {
                    if is_boundary {
                        return None;
                    }
                    index += 1;
                    Quantifier::ZeroOrMore
                }
                Some('+') => {
                    if is_boundary {
                        return None;
                    }
                    index += 1;
                    Quantifier::OneOrMore
                }
                Some('?') => {
                    if is_boundary {
                        return None;
                    }
                    index += 1;
                    Quantifier::Optional
                }
                _ => Quantifier::One,
            };
            tokens.push(RegexToken { atom, quantifier });
        }
        Some(Self {
            anchored_start,
            anchored_end,
            tokens,
        })
    }

    /// Bottom-up dynamic programming over (token, position), O(tokens * chars).
    /// Unanchored search is represented by accepting token 0 at any start
    /// position, so the whole match still costs only one DP table.
    fn matches(&self, value: &str) -> bool {
        let chars = value.chars().collect::<Vec<_>>();
        let length = chars.len();
        let mut next = vec![false; length + 1];
        for (position, accepted) in next.iter_mut().enumerate() {
            *accepted = !self.anchored_end || position == length;
        }
        let mut current = vec![false; length + 1];
        for token in self.tokens.iter().rev() {
            current.fill(false);
            match &token.atom {
                RegexAtom::Boundary { negated } => {
                    for position in (0..=length).rev() {
                        let left = position > 0 && is_word_char(chars[position - 1]);
                        let right = position < length && is_word_char(chars[position]);
                        let boundary = left != right;
                        let assertion = if *negated { !boundary } else { boundary };
                        current[position] = assertion && next[position];
                    }
                }
                atom => {
                    for position in (0..=length).rev() {
                        let matches_char = position < length && atom_matches(atom, chars[position]);
                        let after = if position < length {
                            next[position + 1]
                        } else {
                            false
                        };
                        let same_token_after = if position < length {
                            current[position + 1]
                        } else {
                            false
                        };
                        current[position] = match token.quantifier {
                            Quantifier::One => matches_char && after,
                            Quantifier::Optional => next[position] || (matches_char && after),
                            Quantifier::ZeroOrMore => {
                                next[position] || (matches_char && same_token_after)
                            }
                            Quantifier::OneOrMore => matches_char && (after || same_token_after),
                        };
                    }
                }
            }
            std::mem::swap(&mut next, &mut current);
        }
        if self.anchored_start {
            next[0]
        } else {
            next.iter().any(|accepted| *accepted)
        }
    }
}

fn atom_matches(atom: &RegexAtom, value: char) -> bool {
    match atom {
        RegexAtom::Literal(expected) => *expected == value,
        RegexAtom::Any => true,
        RegexAtom::Class {
            negated,
            ranges,
            predicates,
        } => {
            let contains = ranges
                .iter()
                .any(|(start, end)| *start <= value && value <= *end)
                || predicates.iter().any(|(predicate, predicate_negated)| {
                    predicate.matches(value) != *predicate_negated
                });
            contains != *negated
        }
        RegexAtom::Boundary { .. } => false,
    }
}

fn is_word_char(value: char) -> bool {
    value.is_alphanumeric() || value == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(process: &str, title: &str, class_name: &str) -> WindowProbe {
        WindowProbe {
            process_name: process.into(),
            title: title.into(),
            class_name: class_name.into(),
            ..WindowProbe::default()
        }
    }

    fn rule(
        process: Option<&str>,
        title: Option<&str>,
        class_name: Option<&str>,
        kind: MatchKind,
    ) -> WindowRule {
        WindowRule {
            enabled: true,
            process_pattern: process.map(str::to_owned),
            title_pattern: title.map(str::to_owned),
            class_pattern: class_name.map(str::to_owned),
            match_kind: kind,
            flags: RuleFlags::all_window_actions(),
            note: String::new(),
        }
    }

    #[test]
    fn exact_contains_glob_and_regex_match_case_insensitively() {
        let value = probe("Editor.EXE", "Design notes", "MainWindow");
        for (kind, pattern) in [
            (MatchKind::Exact, "editor.exe"),
            (MatchKind::Contains, "DITOR"),
            (MatchKind::Glob, "*.exe"),
            (MatchKind::Regex, r"^editor\.exe$"),
        ] {
            assert!(
                RuleMatcher::new(
                    ListMode::Blacklist,
                    &[rule(Some(pattern), None, None, kind)]
                )
                .evaluate(&value)
                .matched_rule_index
                .is_some()
            );
        }
    }

    #[test]
    fn title_and_class_patterns_are_both_required() {
        let value = probe("editor.exe", "Design notes", "MainWindow");
        let matching = rule(None, Some("Design*"), Some("Main?indow"), MatchKind::Glob);
        let mismatch = rule(None, Some("Design*"), Some("Other*"), MatchKind::Glob);
        assert!(
            RuleMatcher::new(ListMode::Blacklist, &[matching])
                .evaluate(&value)
                .matched_rule_index
                .is_some()
        );
        assert!(
            RuleMatcher::new(ListMode::Blacklist, &[mismatch])
                .evaluate(&value)
                .matched_rule_index
                .is_none()
        );
    }

    #[test]
    fn disabled_rules_and_whitelist_mode_have_clear_defaults() {
        let value = probe("editor.exe", "Design notes", "MainWindow");
        let mut disabled = rule(Some("*.exe"), None, None, MatchKind::Glob);
        disabled.enabled = false;
        let denied = RuleMatcher::new(ListMode::Whitelist, &[disabled]).evaluate(&value);
        assert!(!denied.allow_move);
        let allowed = RuleMatcher::new(
            ListMode::Whitelist,
            &[rule(Some("*.exe"), None, None, MatchKind::Glob)],
        )
        .evaluate(&value);
        assert!(allowed.allow_move && allowed.allow_resize && allowed.allow_wheel);
    }

    #[test]
    fn blacklist_flags_are_applied_independently_and_union_by_priority() {
        let value = probe("editor.exe", "Design notes", "MainWindow");
        let mut wheel = rule(Some("*.exe"), None, None, MatchKind::Glob);
        wheel.flags = RuleFlags {
            block_wheel: true,
            ..RuleFlags::default()
        };
        let mut move_rule = rule(Some("editor.exe"), None, None, MatchKind::Exact);
        move_rule.flags = RuleFlags {
            block_move: true,
            ..RuleFlags::default()
        };
        let policy = RuleMatcher::new(ListMode::Blacklist, &[wheel, move_rule]).evaluate(&value);
        assert!(!policy.allow_move);
        assert!(!policy.allow_wheel);
        assert!(policy.allow_resize && policy.allow_snap);
    }

    #[test]
    fn protected_processes_cannot_be_killed_or_paused() {
        let probe = probe("C:\\Windows\\explorer.exe", "Desktop", "Progman");
        let policy = RuleMatcher::new(ListMode::Whitelist, &[]).evaluate(&probe);
        assert!(is_protected_process(&probe.process_name));
        assert!(!policy.allow_kill && !policy.allow_pause);
        assert!(is_protected_process("RUSTSNAP.EXE"));
    }

    #[test]
    fn regex_handles_escaped_dollar_and_limits_backtracking() {
        let value = probe("editor.exe", "price$100", "MainWindow");
        let escaped = rule(None, Some(r"price\$"), None, MatchKind::Regex);
        assert!(
            RuleMatcher::new(ListMode::Blacklist, &[escaped])
                .evaluate(&value)
                .matched_rule_index
                .is_some()
        );
        let literal_end = rule(None, Some(r"100\$"), None, MatchKind::Regex);
        assert!(
            RuleMatcher::new(ListMode::Blacklist, &[literal_end])
                .evaluate(&value)
                .matched_rule_index
                .is_none()
        );
        let slow_probe = probe("x.exe", &"a".repeat(60), "W");
        let slow_rule = rule(None, Some("a*a*a*a*a*a*b"), None, MatchKind::Regex);
        assert!(
            RuleMatcher::new(ListMode::Blacklist, &[slow_rule])
                .evaluate(&slow_probe)
                .matched_rule_index
                .is_none()
        );
    }

    #[test]
    fn whitelist_kill_requires_a_matching_rule_and_protect_always_wins() {
        let value = probe("editor.exe", "Design notes", "MainWindow");
        let denied = RuleMatcher::new(ListMode::Whitelist, &[]).evaluate(&value);
        assert!(!denied.allow_kill && !denied.allow_pause);

        let allowed = RuleMatcher::new(
            ListMode::Whitelist,
            &[rule(Some("editor.exe"), None, None, MatchKind::Exact)],
        )
        .evaluate(&value);
        assert!(allowed.allow_kill);

        let mut protected = rule(Some("editor.exe"), None, None, MatchKind::Exact);
        protected.flags = RuleFlags {
            protect_kill_pause: true,
            ..RuleFlags::default()
        };
        let protected_policy = RuleMatcher::new(ListMode::Whitelist, &[protected]).evaluate(&value);
        assert!(!protected_policy.allow_kill && !protected_policy.allow_pause);

        let system = probe("explorer.exe", "Desktop", "Progman");
        let system_policy = RuleMatcher::new(
            ListMode::Whitelist,
            &[rule(Some("*.exe"), None, None, MatchKind::Glob)],
        )
        .evaluate(&system);
        assert!(!system_policy.allow_kill && !system_policy.allow_pause);
    }

    #[test]
    fn failed_identity_denies_every_action_in_both_modes() {
        let mut value = probe("editor.exe", "Design notes", "MainWindow");
        value.identity_failed = true;
        for mode in [ListMode::Blacklist, ListMode::Whitelist] {
            let policy =
                RuleMatcher::new(mode, &[rule(Some("*.exe"), None, None, MatchKind::Glob)])
                    .evaluate(&value);
            assert!(!policy.allow_move);
            assert!(!policy.allow_resize);
            assert!(!policy.allow_snap);
            assert!(!policy.allow_wheel);
            assert!(!policy.allow_kill);
            assert!(!policy.allow_pause);
            assert!(!policy.treat_mdi_as_normal);
        }
    }

    #[test]
    fn empty_patterns_are_ignored_consistently() {
        let value = probe("notepad.exe", "Some title", "Notepad");
        let empty = rule(Some("notepad.exe"), Some(""), None, MatchKind::Glob);
        assert!(!RuleMatcher::valid_rule(&rule(
            None,
            Some(""),
            None,
            MatchKind::Glob
        )));
        let matcher = RuleMatcher::new(ListMode::Blacklist, &[empty]);
        let policy = matcher.evaluate(&value);
        assert!(policy.matched_rule_index.is_some());
        assert!(!policy.allow_move);
    }

    #[test]
    fn regex_dp_finds_match_after_long_prefix() {
        let pattern = format!("{}b", "a".repeat(11));
        let value = format!("{}{}", "a".repeat(1000), pattern);
        let regex = rule(None, Some(&pattern), None, MatchKind::Regex);
        assert!(RuleMatcher::valid_rule(&regex));
        let policy =
            RuleMatcher::new(ListMode::Blacklist, &[regex]).evaluate(&probe("x.exe", &value, "W"));
        assert!(policy.matched_rule_index.is_some());
    }

    #[test]
    fn regex_supports_digit_word_space_and_boundaries() {
        for (pattern, title, expected) in [
            (r"\d+", "build-123", true),
            (r"\d+", "build-abc", false),
            (r"\w+@\w+", "user@host", true),
            (r"^\s*$", "   \t", true),
            (r"\bword\b", "a word here", true),
            (r"\bword\b", "swordfish", false),
            (r"^[\dA-F]+$", "12AF9", true),
            (r"^[^\d]+$", "abc", true),
        ] {
            let regex = rule(None, Some(pattern), None, MatchKind::Regex);
            assert!(RuleMatcher::valid_rule(&regex), "pattern {pattern}");
            let policy = RuleMatcher::new(ListMode::Blacklist, &[regex])
                .evaluate(&probe("x.exe", title, "W"));
            assert_eq!(
                policy.matched_rule_index.is_some(),
                expected,
                "pattern {pattern} on {title:?}"
            );
        }
        let rejected = rule(None, Some(r"\q"), None, MatchKind::Regex);
        assert!(!RuleMatcher::valid_rule(&rejected));
    }

    #[test]
    fn regex_handles_escaped_class_end_and_literal_dollar() {
        let class = rule(None, Some(r"[\]]"), None, MatchKind::Regex);
        assert!(RuleMatcher::valid_rule(&class));
        let matched =
            RuleMatcher::new(ListMode::Blacklist, &[class]).evaluate(&probe("x.exe", "]", "W"));
        assert!(matched.matched_rule_index.is_some());
        let dollar = rule(None, Some(r"price\$"), None, MatchKind::Regex);
        let policy = RuleMatcher::new(ListMode::Blacklist, &[dollar]).evaluate(&probe(
            "x.exe",
            "price$100",
            "W",
        ));
        assert!(policy.matched_rule_index.is_some());
    }
}
