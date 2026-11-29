//! Plain-language names for bindings a person can insert.
//!
//! The strings here are keyloom's. A search hit still becomes one binding
//! span in the keymap file.

use std::sync::OnceLock;

pub struct KeyAction {
    pub binding: String,
    pub title: String,
    pub detail: String,
    pub legend: String,
    pub group: &'static str,
    featured: bool,
}

pub fn search_actions(query: &str) -> Vec<&'static KeyAction> {
    let actions = actions();
    let query = query.trim();
    if query.is_empty() {
        return actions.iter().filter(|action| action.featured).collect();
    }
    let mut found: Vec<(u8, &KeyAction)> = actions
        .iter()
        .filter_map(|action| score(action, query).map(|rank| (rank, action)))
        .collect();
    found.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.title.cmp(&right.1.title))
    });
    found.truncate(8);
    found.into_iter().map(|(_, action)| action).collect()
}

fn actions() -> &'static [KeyAction] {
    static ALL: OnceLock<Vec<KeyAction>> = OnceLock::new();
    ALL.get_or_init(build)
}

fn build() -> Vec<KeyAction> {
    let mut actions = Vec::new();
    for (binding, title, detail, legend, group, featured) in ROWS {
        actions.push(KeyAction {
            binding: (*binding).to_owned(),
            title: (*title).to_owned(),
            detail: (*detail).to_owned(),
            legend: (*legend).to_owned(),
            group,
            featured: *featured,
        });
    }
    for letter in 'A'..='Z' {
        actions.push(KeyAction {
            binding: format!("&kp {letter}"),
            title: letter.to_string(),
            detail: format!("The letter {letter}."),
            legend: letter.to_string(),
            group: "Letters",
            featured: false,
        });
    }
    for digit in 0..10 {
        actions.push(KeyAction {
            binding: format!("&kp N{digit}"),
            title: digit.to_string(),
            detail: format!("The number {digit} on the number row."),
            legend: digit.to_string(),
            group: "Numbers",
            featured: false,
        });
        actions.push(KeyAction {
            binding: format!("&kp KP_N{digit}"),
            title: format!("Keypad {digit}"),
            detail: format!("The number {digit} on the keypad layer."),
            legend: digit.to_string(),
            group: "Keypad",
            featured: false,
        });
    }
    for function in 1..=12 {
        actions.push(KeyAction {
            binding: format!("&kp F{function}"),
            title: format!("F{function}"),
            detail: format!("Function key F{function}."),
            legend: format!("F{function}"),
            group: "Function",
            featured: false,
        });
    }
    actions
}

fn score(action: &KeyAction, query: &str) -> Option<u8> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let blob = format!(
        "{} {} {} {}",
        action.title, action.detail, action.legend, action.binding
    )
    .to_lowercase();
    if !words.iter().all(|word| blob.contains(word)) {
        return None;
    }
    let title = action.title.to_lowercase();
    let legend = action.legend.to_lowercase();
    if title == query {
        Some(0)
    } else if legend == query {
        Some(1)
    } else if title.starts_with(&query) {
        Some(2)
    } else {
        Some(3)
    }
}

const ROWS: &[(&str, &str, &str, &str, &str, bool)] = &[
    (
        "&kp BSPC",
        "Backspace",
        "Deletes the character before the cursor. Also called Bksp.",
        "Bksp",
        "Editing",
        true,
    ),
    (
        "&kp DEL",
        "Delete",
        "Deletes the character after the cursor.",
        "Del",
        "Editing",
        true,
    ),
    (
        "&kp ENTER",
        "Enter",
        "Starts a new line or confirms a dialog.",
        "Enter",
        "Editing",
        true,
    ),
    (
        "&kp ESC",
        "Escape",
        "Leaves a dialog or a mode.",
        "Esc",
        "Editing",
        true,
    ),
    (
        "&kp LSHFT",
        "Left shift",
        "Shift, held on the left side. Also called Lshift.",
        "Shift",
        "Modifiers",
        true,
    ),
    (
        "&kp LCTRL",
        "Left control",
        "Control, held on the left side. Also called Ctrl.",
        "Ctrl",
        "Modifiers",
        true,
    ),
    (
        "&mo 2",
        "Hold layer 2",
        "While held, keys do what layer 2 says. On the stock Adv360 that layer is the function row.",
        "Mo 2",
        "Layers",
        true,
    ),
    (
        "&trans",
        "Same as the layer below",
        "This key does whatever the next layer down says.",
        "·",
        "Layers",
        true,
    ),
    (
        "&kp TAB",
        "Tab",
        "Moves to the next field or inserts a tab.",
        "Tab",
        "Editing",
        false,
    ),
    (
        "&kp SPACE",
        "Space",
        "Inserts a space.",
        "Space",
        "Editing",
        false,
    ),
    (
        "&none",
        "Do nothing",
        "This key sends nothing.",
        "",
        "Layers",
        false,
    ),
    (
        "&kp RSHFT",
        "Right shift",
        "Shift, held on the right side.",
        "Shift",
        "Modifiers",
        false,
    ),
    (
        "&kp RCTRL",
        "Right control",
        "Control, held on the right side.",
        "Ctrl",
        "Modifiers",
        false,
    ),
    (
        "&kp LALT",
        "Left alt",
        "Alt, held on the left side. Also called Option on a Mac.",
        "Alt",
        "Modifiers",
        false,
    ),
    (
        "&kp RALT",
        "Right alt",
        "Alt, held on the right side.",
        "Alt",
        "Modifiers",
        false,
    ),
    (
        "&kp LGUI",
        "Left gui",
        "The logo key on the left. Windows, Command, or Super.",
        "Gui",
        "Modifiers",
        false,
    ),
    (
        "&kp RGUI",
        "Right gui",
        "The logo key on the right.",
        "Gui",
        "Modifiers",
        false,
    ),
    (
        "&kp CAPS",
        "Caps lock",
        "Toggles caps lock.",
        "Caps",
        "Editing",
        false,
    ),
    (
        "&caps_word",
        "Caps word",
        "Capitalizes one word, then turns itself off.",
        "Caps",
        "Editing",
        false,
    ),
    (
        "&kp EQUAL",
        "Equals",
        "The equals sign.",
        "=",
        "Punctuation",
        false,
    ),
    (
        "&kp MINUS",
        "Minus",
        "The hyphen or minus sign.",
        "-",
        "Punctuation",
        false,
    ),
    (
        "&kp GRAVE",
        "Grave",
        "The backtick.",
        "`",
        "Punctuation",
        false,
    ),
    (
        "&kp LBKT",
        "Left bracket",
        "The [ key.",
        "[",
        "Punctuation",
        false,
    ),
    (
        "&kp RBKT",
        "Right bracket",
        "The ] key.",
        "]",
        "Punctuation",
        false,
    ),
    (
        "&kp BSLH",
        "Backslash",
        "The \\ key.",
        "\\",
        "Punctuation",
        false,
    ),
    (
        "&kp SEMI",
        "Semicolon",
        "The ; key.",
        ";",
        "Punctuation",
        false,
    ),
    ("&kp SQT", "Quote", "The ' key.", "'", "Punctuation", false),
    (
        "&kp COMMA",
        "Comma",
        "The , key.",
        ",",
        "Punctuation",
        false,
    ),
    ("&kp DOT", "Period", "The . key.", ".", "Punctuation", false),
    ("&kp FSLH", "Slash", "The / key.", "/", "Punctuation", false),
    (
        "&kp LEFT",
        "Left arrow",
        "Moves the cursor left.",
        "Left",
        "Navigation",
        false,
    ),
    (
        "&kp RIGHT",
        "Right arrow",
        "Moves the cursor right.",
        "Right",
        "Navigation",
        false,
    ),
    (
        "&kp UP",
        "Up arrow",
        "Moves the cursor up.",
        "Up",
        "Navigation",
        false,
    ),
    (
        "&kp DOWN",
        "Down arrow",
        "Moves the cursor down.",
        "Down",
        "Navigation",
        false,
    ),
    (
        "&kp HOME",
        "Home",
        "Moves to the start of the line.",
        "Home",
        "Navigation",
        false,
    ),
    (
        "&kp END",
        "End",
        "Moves to the end of the line.",
        "End",
        "Navigation",
        false,
    ),
    (
        "&kp PG_UP",
        "Page up",
        "Moves up one page.",
        "PgUp",
        "Navigation",
        false,
    ),
    (
        "&kp PG_DN",
        "Page down",
        "Moves down one page.",
        "PgDn",
        "Navigation",
        false,
    ),
    (
        "&mo 1",
        "Hold layer 1",
        "While held, keys do what layer 1 says.",
        "Mo 1",
        "Layers",
        false,
    ),
    (
        "&mo 3",
        "Hold layer 3",
        "While held, keys do what layer 3 says. On the stock Adv360 that layer holds the programming keys.",
        "Mo 3",
        "Layers",
        false,
    ),
    (
        "&tog 1",
        "Toggle layer 1",
        "Switches layer 1 on, and the next press switches it off.",
        "Tog 1",
        "Layers",
        false,
    ),
    (
        "&to 0",
        "Go to base layer",
        "Switches to layer 0 and stays there.",
        "To 0",
        "Layers",
        false,
    ),
    (
        "&mkp LCLK",
        "Left click",
        "A left mouse click.",
        "Lmb",
        "Mouse",
        false,
    ),
    (
        "&mkp RCLK",
        "Right click",
        "A right mouse click.",
        "Rmb",
        "Mouse",
        false,
    ),
    (
        "&mkp MCLK",
        "Middle click",
        "A middle mouse click.",
        "Mmb",
        "Mouse",
        false,
    ),
    (
        "&mmv MOVE_UP",
        "Mouse up",
        "Moves the pointer up.",
        "M↑",
        "Mouse",
        false,
    ),
    (
        "&mmv MOVE_DOWN",
        "Mouse down",
        "Moves the pointer down.",
        "M↓",
        "Mouse",
        false,
    ),
    (
        "&mmv MOVE_LEFT",
        "Mouse left",
        "Moves the pointer left.",
        "M←",
        "Mouse",
        false,
    ),
    (
        "&mmv MOVE_RIGHT",
        "Mouse right",
        "Moves the pointer right.",
        "M→",
        "Mouse",
        false,
    ),
    (
        "&bt BT_SEL 0",
        "Bluetooth profile 1",
        "Selects the first paired computer.",
        "BT 0",
        "Bluetooth",
        false,
    ),
    (
        "&bt BT_CLR",
        "Clear Bluetooth",
        "Forgets the paired computers.",
        "BT clr",
        "Bluetooth",
        false,
    ),
    (
        "&bl BL_TOG",
        "Toggle backlight",
        "Turns the key backlight on or off.",
        "Light",
        "Lighting",
        false,
    ),
    (
        "&bl BL_INC",
        "Brighter backlight",
        "Turns the backlight up.",
        "Light",
        "Lighting",
        false,
    ),
    (
        "&bl BL_DEC",
        "Dimmer backlight",
        "Turns the backlight down.",
        "Light",
        "Lighting",
        false,
    ),
    (
        "&rgb_ug RGB_TOG",
        "Toggle indicator lights",
        "Turns the indicator LEDs on or off.",
        "RGB",
        "Lighting",
        false,
    ),
    (
        "&studio_unlock",
        "Unlock programming",
        "The key combination live tools ask for before they will change the keyboard.",
        "Studio",
        "System",
        false,
    ),
    (
        "&bootloader",
        "Bootloader",
        "Reboots that half into the firmware updater. Use it only when you mean to flash.",
        "Reset",
        "System",
        false,
    ),
];

#[cfg(test)]
mod tests {
    use super::search_actions;

    #[test]
    fn an_empty_search_offers_a_short_start_list() {
        let found = search_actions("  ");
        assert!(found.len() <= 8);
        assert!(found.len() >= 6);
        assert_eq!(found[0].binding, "&kp BSPC");
        assert!(found.iter().any(|action| action.binding == "&trans"));
    }

    #[test]
    fn plain_words_and_the_printed_legend_find_the_same_binding() {
        assert_eq!(search_actions("equals")[0].binding, "&kp EQUAL");
        assert_eq!(search_actions("=")[0].binding, "&kp EQUAL");
        assert_eq!(search_actions("bksp")[0].binding, "&kp BSPC");
        assert_eq!(search_actions("backspace")[0].binding, "&kp BSPC");
    }

    #[test]
    fn a_letter_query_prefers_that_letter() {
        assert_eq!(search_actions("q")[0].binding, "&kp Q");
        assert_eq!(search_actions("Q")[0].title, "Q");
    }

    #[test]
    fn several_words_must_all_match() {
        let found = search_actions("hold layer 2");
        assert_eq!(found[0].binding, "&mo 2");
        assert!(search_actions("hold layer 9").is_empty());
    }

    #[test]
    fn results_stay_short() {
        assert!(search_actions("a").len() <= 8);
        assert!(!search_actions("a").is_empty());
    }
}
