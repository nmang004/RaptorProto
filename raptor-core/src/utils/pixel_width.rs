/// Estimates the pixel width of a title tag as rendered in Google SERP results.
///
/// Uses Arial ~20px font metrics for title display.
pub fn estimate_title_pixel_width(text: &str) -> u32 {
    estimate_pixel_width(text, CharWidthProfile::Title)
}

/// Estimates the pixel width of a meta description as rendered in Google SERP results.
///
/// Uses Arial ~14px font metrics for description display.
pub fn estimate_description_pixel_width(text: &str) -> u32 {
    estimate_pixel_width(text, CharWidthProfile::Description)
}

#[derive(Clone, Copy)]
enum CharWidthProfile {
    /// Arial ~20px (title tag in SERP)
    Title,
    /// Arial ~14px (meta description in SERP)
    Description,
}

impl CharWidthProfile {
    fn wide(self) -> u32 {
        match self {
            Self::Title => 17,
            Self::Description => 12,
        }
    }

    fn uppercase(self) -> u32 {
        match self {
            Self::Title => 13,
            Self::Description => 9,
        }
    }

    fn lowercase(self) -> u32 {
        match self {
            Self::Title => 11,
            Self::Description => 8,
        }
    }

    fn narrow(self) -> u32 {
        match self {
            Self::Title => 6,
            Self::Description => 4,
        }
    }

    fn digit(self) -> u32 {
        match self {
            Self::Title => 11,
            Self::Description => 8,
        }
    }

    fn space(self) -> u32 {
        match self {
            Self::Title => 5,
            Self::Description => 4,
        }
    }

    fn default_width(self) -> u32 {
        match self {
            Self::Title => 11,
            Self::Description => 8,
        }
    }
}

fn estimate_pixel_width(text: &str, profile: CharWidthProfile) -> u32 {
    text.chars().map(|c| char_width(c, profile)).sum()
}

fn char_width(c: char, profile: CharWidthProfile) -> u32 {
    match c {
        // Wide characters
        'M' | 'W' | 'm' | 'w' => profile.wide(),
        // Narrow characters
        'i' | 'l' | 't' | 'f' | 'j' | '1' | '!' | '.' | ',' | ':' | ';' | '|' | '\'' | '"' => {
            profile.narrow()
        }
        // Space
        ' ' => profile.space(),
        // Digits (except 1, handled above)
        '0' | '2'..='9' => profile.digit(),
        // Uppercase letters (except wide ones handled above)
        'A'..='L' | 'N'..='V' | 'X'..='Z' => profile.uppercase(),
        // Lowercase letters (except wide and narrow ones handled above)
        'a'..='h' | 'k' | 'n' | 'o' | 'p'..='s' | 'u' | 'v' | 'x' | 'y' | 'z' => {
            profile.lowercase()
        }
        // Default for any other character
        _ => profile.default_width(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_string_returns_zero() {
        assert_eq!(estimate_title_pixel_width(""), 0);
        assert_eq!(estimate_description_pixel_width(""), 0);
    }

    #[test]
    fn test_short_title_under_limit() {
        // "Hello World" should be well under the 561px SERP title limit
        let width = estimate_title_pixel_width("Hello World");
        assert!(
            width < 561,
            "Short title 'Hello World' should be under 561px, got {width}"
        );
    }

    #[test]
    fn test_long_title_exceeds_limit() {
        // A very long title should exceed the 561px SERP title limit
        let long_title =
            "This Is A Very Long Title That Should Definitely Exceed The Google SERP Display Limit";
        let width = estimate_title_pixel_width(long_title);
        assert!(width > 561, "Long title should exceed 561px, got {width}");
    }

    #[test]
    fn test_short_description_under_limit() {
        // A short description should be well under the 985px SERP description limit
        let width = estimate_description_pixel_width("A short meta description.");
        assert!(
            width < 985,
            "Short description should be under 985px, got {width}"
        );
    }

    #[test]
    fn test_wide_chars_produce_larger_width() {
        let narrow = estimate_title_pixel_width("iiiiii");
        let wide = estimate_title_pixel_width("MWMWMW");
        assert!(
            wide > narrow,
            "Wide chars should produce larger width: wide={wide}, narrow={narrow}"
        );
    }

    #[test]
    fn test_description_smaller_than_title() {
        let text = "Same text for comparison";
        let title_width = estimate_title_pixel_width(text);
        let desc_width = estimate_description_pixel_width(text);
        assert!(
            title_width > desc_width,
            "Title width ({title_width}) should be larger than description width ({desc_width})"
        );
    }
}
