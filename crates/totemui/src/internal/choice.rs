//! Moving among several choices with the keyboard.

/// Which arrow keys move a choice, besides left and right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrows {
    /// None.
    Across,
    /// Down goes on and up goes back, as in a list.
    List,
    /// Up goes on and down goes back, as when turning a dial.
    Dial,
}

/// Where a key moves the choice at `index`, among `count` that wrap around. Without a choice,
/// going on starts at the first and going back at the last.
pub(crate) fn destination(
    key: &str,
    arrows: Arrows,
    index: Option<usize>,
    count: usize,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let on = index.map_or_default(|index| (index + 1) % count);
    let back = index.map_or(last, |index| (index + last) % count);
    Some(match (key, arrows) {
        ("right", _) | ("down", Arrows::List) | ("up", Arrows::Dial) => on,
        ("left", _) | ("up", Arrows::List) | ("down", Arrows::Dial) => back,
        ("home", _) => 0,
        ("end", _) => last,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_around() {
        use Arrows::{Across, Dial, List};
        for (key, arrows, index, to) in [
            ("right", Across, Some(2), Some(0)),
            ("left", Across, Some(0), Some(2)),
            ("down", Across, Some(0), None),
            ("up", Across, Some(0), None),
            ("down", List, Some(0), Some(1)),
            ("up", List, Some(0), Some(2)),
            ("up", Dial, Some(0), Some(1)),
            ("down", Dial, Some(0), Some(2)),
            ("up", Dial, None, Some(0)),
            ("left", Dial, None, Some(2)),
            ("home", List, Some(2), Some(0)),
            ("end", List, None, Some(2)),
            ("a", List, Some(0), None),
        ] {
            assert_eq!(destination(key, arrows, index, 3), to, "{key} {arrows:?}");
        }
        assert_eq!(destination("home", Dial, None, 0), None);
    }
}
