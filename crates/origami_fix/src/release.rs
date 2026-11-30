//! The ABAP release a source must compile against (`abap_release`,
//! docs/REWRITES.md "Configuration").

use std::fmt;

/// An ABAP release, such as 7.54. Releases compare by their number, as ABAP
/// Cleaner compares them (`Rule.isCleanupAllowedFor`): 7.02 < 7.40 < 7.58 <
/// 8.16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Release(u16);

impl Release {
    /// Release `major`.`minor`, e.g. `Release::new(7, 54)`.
    pub const fn new(major: u8, minor: u8) -> Release {
        Release(major as u16 * 100 + minor as u16)
    }

    /// Reads `7.54` (the spelling of ABAP Cleaner's release list and of
    /// SAP's release notes) or `754` (that of ABAP Cleaner's `--release` and
    /// of the release ADT reports for a system): a major release 7, 8 or 9
    /// and two digits of minor release. Anything else is `None`.
    pub fn parse(s: &str) -> Option<Release> {
        let b = s.as_bytes();
        let digits = match b {
            [m, b'.', x, y] | [m, x, y] => [*m, *x, *y],
            _ => return None,
        };
        if !digits.iter().all(u8::is_ascii_digit) || !(b'7'..=b'9').contains(&digits[0]) {
            return None;
        }
        let [m, x, y] = digits.map(|d| d - b'0');
        Some(Release::new(m, x * 10 + y))
    }
}

/// `7.54`.
impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:02}", self.0 / 100, self.0 % 100)
    }
}

#[cfg(test)]
mod tests {
    use super::Release;

    #[test]
    fn both_spellings_and_their_order() {
        let r = |s| Release::parse(s);
        assert_eq!(r("7.54"), Some(Release::new(7, 54)));
        assert_eq!(r("754"), r("7.54"));
        assert_eq!(r("7.02"), Some(Release::new(7, 2)));
        assert_eq!(r("8.16"), Some(Release::new(8, 16)));
        assert!(r("7.02") < r("7.40") && r("7.40") < r("7.58") && r("7.58") < r("8.16"));
        assert_eq!(Release::new(7, 2).to_string(), "7.02");
        assert_eq!(Release::new(9, 10).to_string(), "9.10");
    }

    #[test]
    fn other_spellings_are_rejected() {
        for s in [
            "", "7", "7.5", "75", "7.540", "7540", "6.20", "620", "4.6C", "7,54", " 7.54", "7.54 ",
            "v7.54", "latest", "7..4", "1.00", "7.5a",
        ] {
            assert_eq!(Release::parse(s), None, "{s:?}");
        }
    }
}
