//! Parsing package managers' text output.
//!
//! winget prints fixed-width tables whose headers are translated on
//! non-English Windows, so columns are found by position, never by header text.

/// The first table in `output`: the rows after the header and its `-----`
/// rule, up to the first blank line (winget prints a footer and sometimes a
/// second table after one). Each row is split into one cell per header column,
/// measured in display columns so wide characters do not shift later cells.
pub fn fixed_width(output: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = output.lines().map(|l| l.trim_end_matches('\r')).collect();
    let Some(rule) = rule_line(&lines) else {
        return Vec::new();
    };
    let Some(header) = rule.checked_sub(1).map(|i| lines[i]) else {
        return Vec::new();
    };
    // The header may follow progress-spinner noise on the same line.
    let header = header.rsplit('\r').next().unwrap_or(header);
    let starts = column_starts(header);
    if starts.is_empty() {
        return Vec::new();
    }
    lines[rule + 1..]
        .iter()
        .take_while(|l| !l.trim().is_empty())
        .map(|line| split_by_width(line, &starts))
        .collect()
}

/// Rows of the first table, split on whitespace: for scoop, whose tables come
/// from PowerShell's Format-Table and whose first column (the app name) never
/// contains spaces.
pub fn words(output: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = output.lines().map(|l| l.trim_end_matches('\r')).collect();
    let Some(rule) = rule_line(&lines) else {
        return Vec::new();
    };
    lines[rule + 1..]
        .iter()
        .take_while(|l| !l.trim().is_empty())
        .map(|l| l.split_whitespace().map(String::from).collect())
        .collect()
}

/// choco's `-r` output: one `name|version[|...]` line per package.
pub fn pipe_separated(output: &str) -> Vec<Vec<String>> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| l.contains('|'))
        .map(|l| l.split('|').map(|c| c.trim().to_string()).collect())
        .collect()
}

/// The `-----` line under a header (winget: all dashes; PowerShell: dashes
/// under each column separated by spaces).
fn rule_line(lines: &[&str]) -> Option<usize> {
    lines.iter().position(|l| {
        let t = l.trim();
        t.starts_with("--") && t.chars().all(|c| c == '-' || c == ' ')
    })
}

/// Starting display column of each header word.
fn column_starts(header: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut width = 0;
    let mut in_word = false;
    for c in header.chars() {
        if c == ' ' {
            in_word = false;
        } else if !in_word {
            in_word = true;
            starts.push(width);
        }
        width += char_width(c);
    }
    starts
}

fn split_by_width(line: &str, starts: &[usize]) -> Vec<String> {
    let mut cells = vec![String::new(); starts.len()];
    let mut width = 0;
    for c in line.chars() {
        let idx = starts.iter().rposition(|s| *s <= width).unwrap_or(0);
        cells[idx].push(c);
        width += char_width(c);
    }
    cells.iter().map(|s| s.trim().to_string()).collect()
}

/// Terminal width of a character: 2 for East Asian wide/fullwidth and emoji.
fn char_width(c: char) -> usize {
    match c as u32 {
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winget_search() {
        let out = "   - \r   \\ \rName                     Id                   Version  Match            Source\r\n\
-----------------------------------------------------------------------------------\r\n\
Mozilla Firefox (en-US)  Mozilla.Firefox      162.0    Moniker: firefox winget\r\n\
火狐浏览器               Mozilla.Firefox.zh   162.0                     winget\r\n";
        let rows = fixed_width(out);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            [
                "Mozilla Firefox (en-US)",
                "Mozilla.Firefox",
                "162.0",
                "Moniker: firefox",
                "winget"
            ]
        );
        // Wide characters in the name must not shift later columns.
        assert_eq!(
            rows[1],
            ["火狐浏览器", "Mozilla.Firefox.zh", "162.0", "", "winget"]
        );
    }

    #[test]
    fn winget_upgrades_stop_before_footer_table() {
        // Real `winget list --upgrade-available` shape, including a version
        // with a space and the second "explicit targeting" table.
        let out = "Name    Id              Version         Available     Source\r\n\
------------------------------------------------------------\r\n\
Git     Git.Git         2.56.1          2.56.1.2      winget\r\n\
Ubisoft Ubisoft.Connect < 175.4.0.13459 175.4.0.13459 winget\r\n\
2 upgrades available.\r\n\
\r\n\
The following packages have an upgrade available, but require explicit targeting for upgrade:\r\n\
Name    Id              Version  Available Source\r\n\
-------------------------------------------------\r\n\
Discord Discord.Discord 1.0.9273 1.0.9274  winget\r\n";
        let rows = fixed_width(out);
        assert_eq!(rows.len(), 3); // the footer line is a row; callers filter it
        assert_eq!(
            rows[1],
            [
                "Ubisoft",
                "Ubisoft.Connect",
                "< 175.4.0.13459",
                "175.4.0.13459",
                "winget"
            ]
        );
        assert!(!rows.iter().any(|r| r[1] == "Discord.Discord"));
    }

    #[test]
    fn localized_headers_parse_the_same() {
        let out = "Nom   ID      Version Disponible Source\n------------------------------------\nGit   Git.Git 2.0     2.1        winget\n";
        assert_eq!(fixed_width(out)[0][1], "Git.Git");
    }

    #[test]
    fn scoop_table() {
        let out = "Installed apps:\n\nName Version Source Updated             Info\n---- ------- ------ -------             ----\n7zip 24.08   main   2024-08-11 10:00:00\ngit  2.46.0  main   2024-08-11 10:00:00\n\n";
        let rows = words(out);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][0], "git");
        assert_eq!(rows[1][1], "2.46.0");
    }

    #[test]
    fn choco_pipes() {
        let out = "Chocolatey v2.3.0\ngit|2.46.0\nnodejs|22.0.0|22.1.0|false\n";
        let rows = pipe_separated(out);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1], ["nodejs", "22.0.0", "22.1.0", "false"]);
    }

    #[test]
    fn no_table() {
        assert!(fixed_width("No package found matching input criteria.\r\n").is_empty());
        assert!(words("nothing here").is_empty());
    }
}
