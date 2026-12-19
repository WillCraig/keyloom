use crate::keymap::without_comments;
use crate::modifiers::{Modifier, modifier_list};

/// Short text for a keycap. The keymap text itself is unchanged.
pub fn key_label(binding: &str) -> String {
    let cleaned = without_comments(binding);
    let binding = cleaned.trim();
    let mut parts = binding.split_whitespace();
    let Some(head) = parts.next() else {
        return String::new();
    };
    let rest: Vec<&str> = parts.collect();
    match head {
        "&trans" => "·".to_owned(),
        "&none" => String::new(),
        "&bootloader" | "&sys_reset" => "Reset".to_owned(),
        "&studio_unlock" => "Studio".to_owned(),
        "&caps_word" => "Caps".to_owned(),
        "&macro_ver" => "Ver".to_owned(),
        "&stp" => {
            if rest.as_slice() == ["STP_BAT"] {
                "Bat".to_owned()
            } else {
                "stp".to_owned()
            }
        }
        "&kp" => match rest.first() {
            Some(code) => wrapped_label(code).unwrap_or_else(|| keycode_label(code)),
            None => "Key".to_owned(),
        },
        "&sk" => match rest.as_slice() {
            [code] if modifier_for_keycode(code).is_some() => {
                format!("Sk {}", keycode_label(code))
            }
            _ => "sk".to_owned(),
        },
        "&mt" => match rest.as_slice() {
            [code, key] if modifier_for_keycode(code).is_some() && plain_token(key) => {
                format!("Mt {} {}", keycode_label(code), keycode_label(key))
            }
            _ => "mt".to_owned(),
        },
        "&mo" => format!("Mo {}", rest.first().copied().unwrap_or("")),
        "&tog" => format!("Tog {}", rest.first().copied().unwrap_or("")),
        "&to" => format!("To {}", rest.first().copied().unwrap_or("")),
        "&lt" => match rest.as_slice() {
            [layer, key] => format!("Lt {layer} {}", keycode_label(key)),
            _ => "Lt".to_owned(),
        },
        "&bt" => bt_label(&rest),
        "&bl" => "Light".to_owned(),
        "&rgb_ug" => "RGB".to_owned(),
        "&msc" | "&mmv" | "&mkp" => mouse_label(&rest),
        other if other.starts_with('&') => other.trim_start_matches('&').to_owned(),
        other => other.to_owned(),
    }
}

/// The modifier row's modifier with this keycode, such as `LSHFT`.
pub(crate) fn modifier_for_keycode(code: &str) -> Option<Modifier> {
    modifier_list()
        .iter()
        .copied()
        .find(|modifier| modifier.keycode == code)
}

/// The modifier row's modifier with this `keys.h` wrapper, such as `LS`.
pub(crate) fn modifier_for_wrap(wrap: &str) -> Option<Modifier> {
    modifier_list()
        .iter()
        .copied()
        .find(|modifier| modifier.wrap == wrap)
}

pub(crate) fn plain_token(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Unwrap known modifier wrappers such as `LS(LC(Q))`, outermost first.
/// Returns the modifiers and the plain keycode inside them.
pub(crate) fn unwrap_modifiers(code: &str) -> Option<(Vec<Modifier>, String)> {
    if plain_token(code) {
        return None;
    }
    let mut modifiers = Vec::new();
    let base = unwrap_into(code, &mut modifiers)?;
    if modifiers.is_empty() {
        return None;
    }
    Some((modifiers, base))
}

fn unwrap_into(text: &str, modifiers: &mut Vec<Modifier>) -> Option<String> {
    if plain_token(text) {
        return Some(text.to_owned());
    }
    let (name, _) = text.split_once('(')?;
    if !text.ends_with(')') {
        return None;
    }
    modifiers.push(modifier_for_wrap(name)?);
    let inner = &text[name.len() + 1..text.len() - 1];
    unwrap_into(inner, modifiers)
}

fn wrapped_label(code: &str) -> Option<String> {
    let (modifiers, base) = unwrap_modifiers(code)?;
    let mut label = String::new();
    for modifier in &modifiers {
        if !label.is_empty() {
            label.push('+');
        }
        label.push_str(&keycode_label(modifier.keycode));
    }
    label.push(' ');
    label.push_str(&keycode_label(&base));
    Some(label)
}

fn bt_label(rest: &[&str]) -> String {
    match rest {
        ["BT_SEL", index] => format!("BT {index}"),
        ["BT_CLR"] => "BT clr".to_owned(),
        _ => "BT".to_owned(),
    }
}

fn mouse_label(rest: &[&str]) -> String {
    let Some(arg) = rest.first().copied() else {
        return "Mouse".to_owned();
    };
    if let Some(value) = arg
        .strip_prefix("MOVE_X(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return format!("X{value}");
    }
    if let Some(value) = arg
        .strip_prefix("MOVE_Y(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return format!("Y{value}");
    }
    match arg {
        "MOVE_UP" => "M↑".to_owned(),
        "MOVE_DOWN" => "M↓".to_owned(),
        "MOVE_LEFT" => "M←".to_owned(),
        "MOVE_RIGHT" => "M→".to_owned(),
        "LCLK" => "Lmb".to_owned(),
        "RCLK" => "Rmb".to_owned(),
        "MCLK" => "Mmb".to_owned(),
        "MB4" => "Mb4".to_owned(),
        "MB5" => "Mb5".to_owned(),
        _ => arg.to_owned(),
    }
}

pub(crate) fn keycode_label(code: &str) -> String {
    if let Some(label) = named_keycode(code) {
        return label.to_owned();
    }
    if let Some(rest) = code.strip_prefix('N')
        && !rest.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return rest.to_owned();
    }
    if code.starts_with('F') && code.len() > 1 && code[1..].chars().all(|c| c.is_ascii_digit()) {
        return code.to_owned();
    }
    code.to_owned()
}

fn named_keycode(code: &str) -> Option<&'static str> {
    Some(match code {
        "EQUAL" => "=",
        "MINUS" => "-",
        "TAB" => "Tab",
        "ESC" => "Esc",
        "BSPC" | "BACKSPACE" => "Bksp",
        "DEL" | "DELETE" => "Del",
        "ENTER" | "RET" => "Enter",
        "SPACE" => "Space",
        "LSHFT" | "RSHFT" => "Shift",
        "LCTRL" | "RCTRL" => "Ctrl",
        "LALT" | "RALT" => "Alt",
        "LGUI" | "RGUI" => "Gui",
        "GRAVE" => "`",
        "CAPS" => "Caps",
        "LEFT" => "Left",
        "RIGHT" => "Right",
        "UP" => "Up",
        "DOWN" => "Down",
        "HOME" => "Home",
        "END" => "End",
        "PG_UP" => "PgUp",
        "PG_DN" => "PgDn",
        "LBKT" => "[",
        "RBKT" => "]",
        "BSLH" => "\\",
        "SEMI" => ";",
        "SQT" => "'",
        "COMMA" => ",",
        "DOT" => ".",
        "FSLH" => "/",
        "INS" => "Ins",
        "COLON" => ":",
        "KP_NUM" => "Num",
        "KP_EQUAL" => "K=",
        "KP_DIVIDE" => "K/",
        "KP_MULTIPLY" => "K*",
        "KP_MINUS" => "K-",
        "KP_PLUS" => "K+",
        "KP_ENTER" => "KEnt",
        "KP_DOT" => "K.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::key_label;

    #[test]
    fn labels_adv360_and_mouse_bindings() {
        assert_eq!(key_label("&kp EQUAL"), "=");
        assert_eq!(key_label("&kp N1"), "1");
        assert_eq!(key_label("&kp N"), "N");
        assert_eq!(key_label("&kp LS(N)"), "Shift N");
        assert_eq!(key_label("&kp Q"), "Q");
        assert_eq!(key_label("&kp BSPC"), "Bksp");
        assert_eq!(key_label("&mo 2"), "Mo 2");
        assert_eq!(key_label("&trans"), "·");
        assert_eq!(key_label("&none"), "");
        assert_eq!(key_label("&bt BT_SEL 0"), "BT 0");
        assert_eq!(key_label("&msc MOVE_X(-64)"), "X-64");
        assert_eq!(key_label("&mmv MOVE_UP"), "M↑");
        assert_eq!(key_label("&mkp LCLK"), "Lmb");
        assert_eq!(key_label("&lt 2 TAB"), "Lt 2 Tab");
        assert_eq!(key_label("&mkp MB4"), "Mb4");
        assert_eq!(key_label("&stp STP_BAT"), "Bat");
        assert_eq!(key_label("&stp STP_OTHER"), "stp");
        assert_eq!(key_label("&kp KP_PLUS"), "K+");
        assert_eq!(key_label("&kp KP_N0"), "KP_N0");
        assert_eq!(key_label("&macro_ver"), "Ver");
        assert_eq!(key_label("&sys_reset"), "Reset");
        assert_eq!(key_label("&bootloader"), "Reset");
        assert_eq!(key_label("&msc MOVE_X(32)"), "X32");
    }

    #[test]
    fn labels_parameterised_modifier_bindings() {
        assert_eq!(key_label("&sk LSHFT"), "Sk Shift");
        assert_eq!(key_label("&sk RCTRL"), "Sk Ctrl");
        assert_eq!(key_label("&sk LGUI"), "Sk Gui");
        assert_eq!(key_label("&mt LSHFT Q"), "Mt Shift Q");
        assert_eq!(key_label("&mt LGUI ENTER"), "Mt Gui Enter");
        assert_eq!(key_label("&mt LSHFT FOO"), "Mt Shift FOO");
        assert_eq!(key_label("&kp LS(Q)"), "Shift Q");
        assert_eq!(key_label("&kp LS(LC(Q))"), "Shift+Ctrl Q");
        assert_eq!(key_label("&lt 2 TAB"), "Lt 2 Tab");
        // Malformed forms fall back to the bare head without panicking.
        assert_eq!(key_label("&sk"), "sk");
        assert_eq!(key_label("&mt LSHFT"), "mt");
        assert_eq!(key_label("&lt"), "Lt");
    }

    #[test]
    fn comments_inside_a_binding_do_not_change_the_label() {
        assert_eq!(key_label("&kp /* why */ A"), "A");
        assert_eq!(key_label("&kp /*a*/ /*b*/ A"), "A");
        assert_eq!(key_label("&lt /*c*/ 2 TAB"), "Lt 2 Tab");
        assert_eq!(key_label("&lt 2 /*d*/ TAB"), "Lt 2 Tab");
        assert_eq!(key_label("&mo /*c*/ 2"), "Mo 2");
        assert_eq!(key_label("&bt BT_SEL /*c*/ 0"), "BT 0");
        assert_eq!(key_label("&kp // why\n A"), "A");
        assert_eq!(key_label("&msc /*c*/ MOVE_X(-64)"), "X-64");
    }
}
