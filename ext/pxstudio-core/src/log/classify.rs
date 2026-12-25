//! Grouping log messages that differ only in numbers, addresses, ids and
//! paths (design §6.8): each message becomes a template, and the template
//! (with the module, see [`Grouper`]) is the key of a group.
//!
//! Placeholders: `<id>` a UUID, `<path>` a quoted path, `<hex>` a `0x` number,
//! `<n>` any other number (with its fraction; a unit after it stays).
use std::{collections::HashMap, io};
use super::{
    query::Data,
    record::{Level, LogRecord},
};
/// `msg` with its UUIDs, quoted paths, hexadecimal numbers and numbers
/// replaced by `<id>`, `<path>`, `<hex>` and `<n>`.
pub fn template(msg: &str) -> String {
    let c: Vec<char> = msg.chars().collect();
    let mut out = String::with_capacity(msg.len());
    let mut i = 0;
    while i < c.len() {
        let prev_word = i > 0 && (c[i - 1].is_ascii_alphanumeric() || c[i - 1] == '_');
        if c[i] == '"' || c[i] == '\'' {
            if let Some(end) = quoted_path(&c, i) {
                out.push(c[i]);
                out.push_str("<path>");
                out.push(c[end]);
                i = end + 1;
                continue;
            }
        }
        if !prev_word && uuid_at(&c, i) {
            out.push_str("<id>");
            i += 36;
            continue;
        }
        if !prev_word && c[i] == '0' && matches!(c.get(i + 1), Some('x' | 'X')) {
            let digits = c[i + 2..].iter().take_while(|d| d.is_ascii_hexdigit()).count();
            if digits > 0 {
                out.push_str("<hex>");
                i += 2 + digits;
                continue;
            }
        }
        if c[i].is_ascii_digit() {
            let mut end = i + c[i..].iter().take_while(|d| d.is_ascii_digit()).count();
            if c.get(end) == Some(&'.') && c.get(end + 1).is_some_and(char::is_ascii_digit) {
                end += 1 + c[end + 1..].iter().take_while(|d| d.is_ascii_digit()).count();
            }
            out.push_str("<n>");
            i = end;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}
/// The index of the closing quote when the quote at `open` encloses a path
/// (absolute, `~`, `./`, `../`, a drive or a UNC path).
fn quoted_path(c: &[char], open: usize) -> Option<usize> {
    let quote = c[open];
    let close = open + 1 + c[open + 1..].iter().position(|&x| x == quote)?;
    let inner: String = c[open + 1..close].iter().collect();
    let drive = inner.len() > 2 && inner.as_bytes()[0].is_ascii_alphabetic() && inner.as_bytes()[1] == b':' && matches!(inner.as_bytes()[2], b'/' | b'\\');
    let path = inner.starts_with(['/', '~', '\\']) || inner.starts_with("./") || inner.starts_with("../") || drive;
    (path && inner.len() > 1 && !inner.contains('\n')).then_some(close)
}
/// Whether a UUID (`8-4-4-4-12` hexadecimal digits) starts at `i`, not
/// followed by more word characters.
fn uuid_at(c: &[char], i: usize) -> bool {
    let Some(s) = c.get(i..i + 36) else { return false };
    let ok = s.iter().enumerate().all(|(k, ch)| if matches!(k, 8 | 13 | 18 | 23) { *ch == '-' } else { ch.is_ascii_hexdigit() });
    ok && !c.get(i + 36).is_some_and(|n| n.is_ascii_alphanumeric() || *n == '_')
}
/// One kind of message.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub template: String,
    pub module: Option<String>,
    pub count: u64,
    pub first_ms: u64,
    pub last_ms: u64,
    /// The most serious level seen.
    pub level: Level,
    /// The first record's source.
    pub source: String,
    /// The first message, as logged.
    pub example: String,
}
/// Collects records into groups.
///
/// The key is the module and the template: a core line such as
/// `got decoder info: 3` has the module `got decoder info` (the module is the
/// lowercase text before the first colon), so without the module `got
/// decoder info: 3` and `got channel info: 3` would both be `<n>`.
#[derive(Default)]
pub struct Grouper {
    groups: HashMap<(Option<String>, String), Group>,
}
impl Grouper {
    pub fn add(&mut self, r: &LogRecord) {
        let key = (r.module.clone(), template(&r.msg));
        match self.groups.get_mut(&key) {
            Some(g) => {
                g.count += 1;
                g.first_ms = g.first_ms.min(r.ts_ms);
                g.last_ms = g.last_ms.max(r.ts_ms);
                g.level = g.level.min(r.level);
            }
            None => {
                let group = Group {
                    template: key.1.clone(),
                    module: r.module.clone(),
                    count: 1,
                    first_ms: r.ts_ms,
                    last_ms: r.ts_ms,
                    level: r.level,
                    source: r.source.clone(),
                    example: r.msg.clone(),
                };
                self.groups.insert(key, group);
            }
        }
    }
    /// The groups, the most frequent first (then the earliest).
    pub fn finish(self) -> Vec<Group> {
        let mut groups: Vec<Group> = self.groups.into_values().collect();
        groups.sort_by(|a, b| b.count.cmp(&a.count).then(a.first_ms.cmp(&b.first_ms)).then_with(|| a.template.cmp(&b.template)));
        groups
    }
}
/// The groups of the records at least as serious as `min_level`.
pub fn group_data(data: &Data, min_level: Level) -> io::Result<Vec<Group>> {
    let mut grouper = Grouper::default();
    data.scan(0, &mut |_, r| {
        if r.level <= min_level {
            grouper.add(&r);
        }
        true
    })?;
    Ok(grouper.finish())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::query::tests::rec;
    #[test]
    fn hex_addresses() {
        assert_eq!(template("bad pointer 0x7fff5fbff8a0 in 0XDEADbeef"), "bad pointer <hex> in <hex>");
        // `0x` without digits is a number and a letter.
        assert_eq!(template("0xg"), "<n>xg");
    }
    #[test]
    fn numbers_fractions_and_units() {
        assert_eq!(template("Found 3 devices"), "Found <n> devices");
        assert_eq!(template("read took 12.5ms of 200 ms"), "read took <n>ms of <n> ms");
        assert_eq!(template("v1.2.3"), "v<n>.<n>");
        assert_eq!(template("ratio 0.25."), "ratio <n>.");
        assert_eq!(template("no digits"), "no digits");
    }
    #[test]
    fn quoted_paths() {
        assert_eq!(template(r#"cannot open "/Users/a b/cap 1.dsl" now"#), r#"cannot open "<path>" now"#);
        assert_eq!(template("cannot open 'C:\\data\\x.dsl'"), "cannot open '<path>'");
        assert_eq!(template("cannot open \"~/x\" and \"../y/z\""), "cannot open \"<path>\" and \"<path>\"");
        // Quoted text that is not a path keeps its text (its numbers still go).
        assert_eq!(template(r#"option "rate" = "5""#), r#"option "rate" = "<n>""#);
        // An apostrophe in prose is not a quote.
        assert_eq!(template("can't open /tmp/x, don't retry"), "can't open /tmp/x, don't retry");
        assert_eq!(template("one quote \"/tmp/x"), "one quote \"/tmp/x");
    }
    #[test]
    fn uuids() {
        assert_eq!(template("session 3f2504e0-4f89-11d3-9a0c-0305e82c3301 closed"), "session <id> closed");
        assert_eq!(template("id 3F2504E0-4F89-11D3-9A0C-0305E82C3301."), "id <id>.");
        // Not a whole UUID: the digits are numbers.
        assert_eq!(template("3f2504e0-4f89-11d3"), "<n>f<n>e<n>-<n>f<n>-<n>d<n>");
        assert_eq!(template("x3f2504e0-4f89-11d3-9a0c-0305e82c3301"), "x<n>f<n>e<n>-<n>f<n>-<n>d<n>-<n>a<n>c-<n>e<n>c<n>");
    }
    #[test]
    fn all_together() {
        assert_eq!(
            template(r#"open "/tmp/a.dsl" failed (0x1f) after 3 tries, id 3f2504e0-4f89-11d3-9a0c-0305e82c3301"#),
            r#"open "<path>" failed (<hex>) after <n> tries, id <id>"#
        );
    }
    #[test]
    fn groups_count_and_order() {
        let records = vec![
            rec(1, Level::Warning, "core", None, "Slow read: 12 ms"),
            rec(5, Level::Error, "core", None, "Slow read: 80 ms"),
            rec(3, Level::Warning, "sr", Some("dslogic"), "Open 0x10 failed"),
            rec(4, Level::Warning, "core", None, "Rare thing"),
            rec(6, Level::Info, "core", None, "Slow read: 1 ms"),
        ];
        let mut g = Grouper::default();
        records.iter().filter(|r| r.level <= Level::Warning).for_each(|r| g.add(r));
        let groups = g.finish();
        assert_eq!(groups.len(), 3);
        let slow = &groups[0];
        assert_eq!((slow.template.as_str(), slow.count, slow.level, slow.example.as_str()), ("Slow read: <n> ms", 2, Level::Error, "Slow read: 12 ms"));
        assert_eq!((slow.first_ms, slow.last_ms), (records[0].ts_ms, records[1].ts_ms));
        // Equal counts: the earlier first.
        assert_eq!(groups[1].template, "Open <hex> failed");
        assert_eq!(groups[1].module.as_deref(), Some("dslogic"));
        assert_eq!(groups[2].template, "Rare thing");
    }
    #[test]
    fn the_module_is_part_of_the_key() {
        let mut g = Grouper::default();
        g.add(&rec(1, Level::Warning, "core", Some("got decoder info"), "3"));
        g.add(&rec(2, Level::Warning, "core", Some("got channel info"), "3"));
        g.add(&rec(3, Level::Warning, "core", Some("got channel info"), "4"));
        let groups = g.finish();
        assert_eq!(groups.iter().map(|g| g.count).collect::<Vec<_>>(), [2, 1]);
    }
}
