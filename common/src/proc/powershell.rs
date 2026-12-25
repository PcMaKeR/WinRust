//! What the text of an elevated PowerShell command needs: values that stay values and cmdlets that are the system's own.

/// `s` as a PowerShell single-quoted string. The typographic quotes U+2018, U+2019, U+201A and U+201B end one just like `'` does,
/// so a folder name or a registry value holding one would run on as code; doubled, each is a plain character.
pub fn quote(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}'..='\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out + "'"
}

/// `body` with cmdlets taken from the system's modules only. PowerShell looks for modules in the user's Documents first, and a
/// `Select-Object.cmd` in a PATH folder wins over a cmdlet that is not loaded yet: neither place needs admin rights to write to.
/// Programs the script starts get this short PATH too: name them by full path.
pub fn script(body: &str) -> String {
    format!(r"$env:PSModulePath=$PSHOME+'\Modules'; $env:Path=$PSHOME; {body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_quote_character_ends_the_string() {
        assert_eq!(quote(r"C:\it's"), r"'C:\it''s'");
        for q in ['\'', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'] {
            assert_eq!(quote(&format!("a{q}; calc; {q}b")), format!("'a{q}{q}; calc; {q}{q}b'"));
        }
        // double quotes, the prime, a backtick and a dollar sign mean nothing inside single quotes
        assert_eq!(quote("\u{201C}\u{2032}`$x\""), "'\u{201C}\u{2032}`$x\"'");
    }

    /// The real interpreter agrees with both helpers, whatever the caller's own module path and PATH are.
    #[test]
    fn powershell_reads_the_value_back_and_only_its_own_folders() {
        let value = "a'\u{2018}\u{2019}\u{201A}\u{201B}; exit 9; '";
        let codes: Vec<String> = value.encode_utf16().map(|c| c.to_string()).collect();
        let body = script(&format!("(({}).ToCharArray() | ForEach-Object {{ [int]$_ }}) -join ' '; $env:PSModulePath -eq $PSHOME+'\\Modules'; $env:Path -eq $PSHOME", quote(value)));
        let out = std::process::Command::new(crate::launch::system_program("powershell")).args(["-NoProfile", "-NonInteractive", "-Command", &body]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).lines().collect::<Vec<_>>(), [codes.join(" ").as_str(), "True", "True"]);
    }
}
