//! What a file declares about itself: the keys of a document's YAML frontmatter, and the
//! `// sugomi-<key>: value` comments of a source file's header. And the days a deadline is
//! counted in.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::config::Claims;

/// A key a file declares, its value, and the line it is at (from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub key: String,
    pub value: String,
    pub line: u32,
}

/// The keys of the `---` frontmatter of `text`: `Ok(None)` when it has none, `Err` when the block
/// is not YAML. Values are text: quotes are dropped, and a key holding a list or a map has the
/// empty value.
pub fn frontmatter(text: &str) -> Result<Option<Vec<Claim>>, String> {
    let mut lines = text.lines().enumerate();
    if lines.next().map(|(_, line)| line.trim_end()) != Some("---") {
        return Ok(None);
    }
    static KEY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([A-Za-z_][\w-]*)\s*:(?:\s+(.*))?$").expect("a valid regex")
    });
    let key = &*KEY;
    let mut claims = Vec::new();
    for (index, line) in lines {
        if line.trim_end() == "---" {
            return Ok(Some(claims));
        }
        let trimmed = line.trim();
        let continued = trimmed.is_empty()
            || trimmed.starts_with('#')
            || line.starts_with([' ', '\t'])
            || line.starts_with("- ");
        if continued {
            continue;
        }
        let Some(captures) = key.captures(line.trim_end()) else {
            return Err(format!("line {} is not `key: value`", index + 1));
        };
        let value = captures.get(2).map_or("", |v| v.as_str()).trim();
        let value = (value.strip_prefix('"').and_then(|v| v.strip_suffix('"')))
            .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(value);
        claims.push(Claim {
            key: captures[1].to_string(),
            value: value.to_string(),
            line: index as u32 + 1,
        });
    }
    Err("it is never closed by `---`".into())
}

/// The `// sugomi-<key>: value` claims of `text`: those of its header, above its first statement,
/// and those below it, where they are not read. A `sugomi-allow` comment is never a claim, nor a
/// marker with no value.
pub fn header(text: &str) -> (Vec<Claim>, Vec<Claim>) {
    static MARKER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"sugomi-([a-z][a-z0-9-]*)\s*:\s*(.*)").expect("a valid regex")
    });
    let marker = &*MARKER;
    let (mut above, mut below) = (Vec::new(), Vec::new());
    let mut in_block = false;
    let mut header = true;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let comment = in_block || trimmed.starts_with("//") || trimmed.starts_with("/*");
        if trimmed.starts_with("/*") || in_block {
            in_block = !trimmed.contains("*/");
        }
        let blank = trimmed.is_empty() || (index == 0 && trimmed.starts_with("#!"));
        if !comment && !blank {
            header = false;
        }
        if !comment {
            continue;
        }
        let Some(captures) = marker.captures(trimmed) else {
            continue;
        };
        let value = captures[2].split("*/").next().expect("a first part").trim();
        if captures[1].starts_with("allow") || value.is_empty() {
            continue;
        }
        let claim = Claim {
            key: captures[1].to_string(),
            value: value.to_string(),
            line: index as u32 + 1,
        };
        match header {
            true => above.push(claim),
            false => below.push(claim),
        }
    }
    (above, below)
}

/// What is wrong with `claims` by `asked`, for a file in the folder `dirname`: each message, at
/// the line of the claim it is about.
pub fn judge(asked: &Claims, claims: &[Claim], dirname: &str) -> Vec<(Option<u32>, String)> {
    let mut wrong = Vec::new();
    let mut by_key: BTreeMap<&str, &Claim> = BTreeMap::new();
    for claim in claims {
        match by_key.get(claim.key.as_str()) {
            Some(first) => wrong.push((
                Some(claim.line),
                format!(
                    "declares `{}` twice, as `{}` and `{}`",
                    claim.key, first.value, claim.value
                ),
            )),
            None => {
                by_key.insert(&claim.key, claim);
            }
        }
    }
    let values = BTreeMap::from([("dirname".to_string(), dirname.to_string())]);
    let expected = asked
        .equals
        .keys()
        .filter(|key| !asked.require.contains(key));
    for key in asked.require.iter().chain(expected) {
        if !by_key.contains_key(key.as_str()) {
            wrong.push((None, format!("declares no `{key}`")));
        }
    }
    for (key, vocabulary) in &asked.one_of {
        if let Some(claim) = by_key.get(key.as_str())
            && !vocabulary.contains(&claim.value)
        {
            let message = format!(
                "declares `{key}` as `{}`, not one of {}",
                claim.value,
                vocabulary.join(", ")
            );
            wrong.push((Some(claim.line), message));
        }
    }
    for (key, template) in &asked.equals {
        let wanted = crate::check::render(template, &values);
        if let Some(claim) = by_key.get(key.as_str())
            && claim.value != wanted
        {
            let message = format!("declares `{key}` as `{}`, not `{wanted}`", claim.value);
            wrong.push((Some(claim.line), message));
        }
    }
    wrong
}

/// The days since 1970-01-01 of a day written `YYYY-MM-DD`.
pub fn day(text: &str) -> Option<i64> {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return None;
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let (year, month, day): (i64, i64, i64) =
        (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let length = [
        31,
        28 + i64::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=12).contains(&month) || !(1..=length[month as usize - 1]).contains(&day) {
        return None;
    }
    // Days from the civil calendar, as Howard Hinnant counts them.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    Some(era * 146_097 + of_era_days - 719_468)
}

/// `args` without `--as-of <day>`, and the day; `Err` with the reason when the day is wrong.
pub fn as_of(args: &[String]) -> Result<(Vec<String>, Option<String>), String> {
    let mut rest = Vec::new();
    let mut day = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg != "--as-of" {
            rest.push(arg.clone());
            continue;
        }
        match args.next() {
            Some(value) if self::day(value).is_some() => day = Some(value.clone()),
            _ => return Err("--as-of takes a day as YYYY-MM-DD".into()),
        }
    }
    Ok((rest, day))
}

/// Today in UTC, as `YYYY-MM-DD`.
pub fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs() as i64;
    civil(seconds.div_euclid(86_400))
}

/// The day `days` after 1970-01-01, as `YYYY-MM-DD`.
pub fn civil(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * of_year + 2) / 153;
    let day = of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(key: &str, value: &str, line: u32) -> Claim {
        Claim {
            key: key.into(),
            value: value.into(),
            line,
        }
    }

    #[test]
    fn frontmatter_reads_the_top_level_keys_as_text() {
        let text = "---\nid: \"one\"\nlevel: 1\n# a comment\nparts:\n  - a\n- b\n\nname: 'x'\n---\n# Title";
        assert_eq!(
            frontmatter(text),
            Ok(Some(vec![
                claim("id", "one", 2),
                claim("level", "1", 3),
                claim("parts", "", 5),
                claim("name", "x", 9),
            ]))
        );
        assert_eq!(frontmatter("# Title\n---"), Ok(None));
        assert_eq!(frontmatter(""), Ok(None));
        assert_eq!(
            frontmatter("---\nid: a"),
            Err("it is never closed by `---`".into())
        );
        assert_eq!(
            frontmatter("---\nnot yaml\n---"),
            Err("line 2 is not `key: value`".into())
        );
    }

    #[test]
    fn header_reads_the_claims_above_the_first_statement() {
        let text = "#!/usr/bin/env node\n// Copyright\n/* licence\n   sugomi-owner: payments */\n\
                    // sugomi-stability: experimental\n// sugomi-allow: not a claim\n\
                    // sugomi-empty:\n'use client';\n// sugomi-owner: late\nconst x = 1;";
        let (above, below) = header(text);
        assert_eq!(
            above,
            [
                claim("owner", "payments", 4),
                claim("stability", "experimental", 5)
            ]
        );
        assert_eq!(below, [claim("owner", "late", 9)]);
        assert_eq!(
            header("/* sugomi-a: b */ x;\n"),
            (vec![claim("a", "b", 1)], vec![])
        );
    }

    #[test]
    fn judge_says_what_is_missing_twice_or_out_of_its_vocabulary() {
        let asked = Claims {
            require: vec!["owner".into()],
            one_of: BTreeMap::from([("level".into(), vec!["1".into(), "2".into()])]),
            equals: BTreeMap::from([
                ("id".into(), "{{raw(dirname)}}".into()),
                ("slug".into(), "{{kebab(dirname)}}".into()),
            ]),
        };
        let claims = [
            claim("level", "3", 1),
            claim("id", "other", 2),
            claim("id", "again", 3),
            claim("level", "1", 4),
        ];
        assert_eq!(
            judge(&asked, &claims, "MyLesson"),
            [
                (
                    Some(3),
                    "declares `id` twice, as `other` and `again`".to_string()
                ),
                (
                    Some(4),
                    "declares `level` twice, as `3` and `1`".to_string()
                ),
                (None, "declares no `owner`".to_string()),
                (None, "declares no `slug`".to_string()),
                (
                    Some(1),
                    "declares `level` as `3`, not one of 1, 2".to_string()
                ),
                (
                    Some(2),
                    "declares `id` as `other`, not `MyLesson`".to_string()
                ),
            ]
        );
        let fine = [
            claim("owner", "a", 1),
            claim("level", "2", 2),
            claim("id", "MyLesson", 3),
            claim("slug", "my-lesson", 4),
        ];
        assert_eq!(judge(&asked, &fine, "MyLesson"), []);
    }

    #[test]
    fn as_of_takes_its_day_out_of_the_args() {
        let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert_eq!(
            as_of(&args(&["--json", "--as-of", "2027-01-15"])),
            Ok((args(&["--json"]), Some("2027-01-15".into())))
        );
        assert_eq!(as_of(&args(&["--json"])), Ok((args(&["--json"]), None)));
        for wrong in [&["--as-of"][..], &["--as-of", "15/01/2027"][..]] {
            assert_eq!(
                as_of(&args(wrong)),
                Err("--as-of takes a day as YYYY-MM-DD".into())
            );
        }
    }

    #[test]
    fn days_are_counted_from_1970_and_written_back() {
        assert_eq!(day("1970-01-01"), Some(0));
        assert_eq!(day("2026-12-01"), Some(20_788));
        assert_eq!(day("2024-02-29"), Some(19_782));
        assert_eq!(day("1969-12-31"), Some(-1));
        for wrong in [
            "2023-02-29",
            "2026-13-01",
            "2026-00-10",
            "26-12-01",
            "2026-1-01",
            "2026-12-1",
            "x",
            "2026-12-0a",
        ] {
            assert_eq!(day(wrong), None, "{wrong}");
        }
        assert_eq!(civil(20_788), "2026-12-01");
        assert_eq!(civil(19_782), "2024-02-29");
        assert_eq!(civil(-1), "1969-12-31");
        assert_eq!(civil(day("2000-03-01").unwrap()), "2000-03-01");
        assert_eq!(day(&today()).map(|d| d > 20_000), Some(true));
    }
}
