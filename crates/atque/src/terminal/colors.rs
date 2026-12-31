//! Text colors, which scenarios can change with MML.

/// Color as red, green and blue.
pub type Rgb = [u8; 3];

/// Colors of Marathon for `$C0` to `$C7`, which Aleph One uses by default.
pub const MARATHON_COLORS: [Rgb; 8] = [
    [0x00, 0xFF, 0x00],
    [0xFF, 0xFF, 0xFF],
    [0xFF, 0x00, 0x00],
    [0x00, 0x9C, 0x00],
    [0x00, 0xB0, 0xC9],
    [0xFF, 0xE7, 0x00],
    [0xAF, 0x00, 0x00],
    [0x0C, 0x00, 0xFF],
];
/// Number of `$C0` among the interface colors in MML.
const FIRST: usize = 18;

/// Colors of Marathon RubiconX, whose MML replaces three of them.
pub const RUBICON_COLORS: [Rgb; 8] = {
    let mut colors = MARATHON_COLORS;
    colors[4] = [0xA4, 0xAD, 0xEB];
    colors[5] = [0xA5, 0xA5, 0xA5];
    colors[7] = [0x71, 0x77, 0xA3];
    colors
};

/// Replaces the colors that an MML file sets.
///
/// # Arguments
///
/// * `colors` - Colors for `$C0` to `$C7`. Those that the file does not set stay
///   as they are.
/// * `script` - Content of the file. What is not a text color is ignored.
///
/// # Returns
///
/// `None` if the file sets no text color.
///
/// # Examples
///
/// ```
/// use atque::terminal::{MARATHON_COLORS, override_colors};
///
/// let mml = r#"<marathon><interface>
///   <color index="23" red="1" green="0.5" blue="0"/>
/// </interface></marathon>"#;
/// let colors = override_colors(MARATHON_COLORS, mml).unwrap();
/// assert_eq!(colors[5], [255, 128, 0]);
/// assert_eq!(colors[0], [0, 255, 0]);
/// assert_eq!(override_colors(MARATHON_COLORS, "<marathon/>"), None);
/// ```
#[must_use]
pub fn override_colors(mut colors: [Rgb; 8], script: &str) -> Option<[Rgb; 8]> {
    let mut found = false;
    let mut in_interface = false;
    for tag in tags(script) {
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next();
        match name {
            Some("interface") => in_interface = !tag.ends_with('/'),
            // The part before the slash of an end tag is empty.
            Some("") if tag.trim_end() == "/interface" => in_interface = false,
            Some("color") if in_interface => {
                let color = attribute(tag, "index")
                    .and_then(|index| index.trim().parse::<usize>().ok()?.checked_sub(FIRST))
                    .and_then(|index| colors.get_mut(index));
                for (part, name) in color.into_iter().flatten().zip(["red", "green", "blue"]) {
                    let value = attribute(tag, name).and_then(|value| value.trim().parse().ok());
                    if let Some(value) = value.filter(|value: &f32| value.is_finite()) {
                        *part = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                        found = true;
                    }
                }
            }
            _ => {}
        }
    }
    found.then_some(colors)
}

/// Returns the content of each tag, without comments.
fn tags(script: &str) -> impl Iterator<Item = &str> {
    let mut rest = script;
    std::iter::from_fn(move || {
        loop {
            rest = &rest[rest.find('<')? + 1..];
            if let Some(comment) = rest.strip_prefix("!--") {
                rest = &comment[comment.find("-->")? + 3..];
                continue;
            }
            let (tag, after) = rest.split_once('>')?;
            rest = after;
            return Some(tag);
        }
    })
}

/// Returns the value of an attribute in a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag.split_once(char::is_whitespace)?.1;
    loop {
        let (key, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| ['"', '\''].contains(c))?;
        let (value, after) = after[1..].split_once(quote)?;
        if key.trim() == name {
            return Some(value);
        }
        rest = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_interface_colors_are_used() {
        let colors = override_colors(
            MARATHON_COLORS,
            "<marathon>\r\n<!-- <interface><color index=\"18\" red=\"1\"/> -->\
             <overhead_map><color index='18' red='1' green='1' blue='1'/></overhead_map>\
             <interface>\n<rect index='19' top='1'/>\
             <color index='22' red='0.643137' green='0.678431' blue='0.921569'/>\
             <color index='23' red='0.647059' green='0.647059' blue='0.647059'/>\
             <color index='25' red='0.443137' green='0.466667' blue='0.639216'/>\
             <color index='5' red='1' green='1' blue='1'/>\
             <color index='26' red='0' green='0' blue='0'/>\
             </interface><color index='19' red='0' green='0' blue='0'/></marathon>",
        );
        assert_eq!(colors, Some(RUBICON_COLORS));
    }

    #[test]
    fn missing_and_damaged_colors_stay() {
        let color = |red| format!("<interface><color index=\"18\" red=\"{red}\"/></interface>");
        let base = [[1, 2, 3]; 8];
        let changed = override_colors(base, &color("2")).unwrap();
        assert_eq!(changed[0], [255, 2, 3]);
        assert_eq!(changed[1..], base[1..]);
        let damaged = ["<interface><color index=\"18", "<", "<!--", "<color =>", ""];
        for script in [&color("x"), &color("NaN")]
            .map(String::as_str)
            .iter()
            .chain(&damaged)
        {
            assert_eq!(override_colors(base, script), None, "{script}");
        }
    }
}
