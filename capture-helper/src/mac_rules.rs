// SPDX-License-Identifier: Apache-2.0
//! The rules of click-by-click capture on a Mac that need no Mac, so they are tested on every computer: how the Mac's
//! accessibility roles are translated into the UI Automation control types that `clicks.rs` speaks (so the app sees the same
//! role names on both systems), which Mac items are password boxes, how a menu item's keyboard shortcut is written, and which
//! click is the second half of a double-click. The part that watches the mouse is in `mac_watch.rs`.

use crate::clicks::Button;

/// The UI Automation control type (the numbers `clicks::role_name`, `clicks::details_allowed` and `clicks::climb_to` use) for a
/// Mac accessibility role and subrole. 0 for a role with no counterpart, which `clicks::role_name` gives no name, so nothing is said.
///
/// A few choices worth knowing: a Mac tab is a radio button with the subrole `AXTabButton`, so it is a tab (whose name is not kept)
/// and not a radio button; a pop-up button (a menu of choices) is a combo box, as Windows calls it; a text area is a text box,
/// whose contents are never kept; a web page is a document; a cell, a row and an outline row are kept as data items, list items
/// and tree items, none of which keep a name; a password box is a text box, though `is_password` stops it being asked about at all.
pub fn control_type(role: &str, subrole: &str) -> i32 {
    match (role, subrole) {
        ("AXRadioButton", "AXTabButton") => 50019, // tab
        ("AXButton" | "AXDisclosureTriangle", _) => 50000, // button
        ("AXMenuButton", _) => 50031, // split button (a button with a menu)
        ("AXCheckBox", _) => 50002, // check box, and a switch (its subrole is AXSwitch)
        ("AXComboBox" | "AXPopUpButton", _) => 50003, // combo box
        ("AXTextField" | "AXTextArea" | "AXSearchField" | "AXSecureTextField", _) => 50004, // text box
        ("AXLink", _) => 50005,
        ("AXImage", _) => 50006,
        ("AXRow", "AXOutlineRow") => 50024, // tree item
        ("AXRow", _) => 50007,              // list item
        ("AXList", _) => 50008,
        ("AXMenu", _) => 50009,
        ("AXMenuBar", _) => 50010,
        ("AXMenuItem" | "AXMenuBarItem", _) => 50011,
        ("AXProgressIndicator" | "AXBusyIndicator" | "AXLevelIndicator", _) => 50012,
        ("AXRadioButton", _) => 50013,
        ("AXScrollBar", _) => 50014,
        ("AXSlider", _) => 50015,
        ("AXIncrementor" | "AXStepper", _) => 50016, // spin box
        ("AXTabGroup", _) => 50018,                // tab list
        ("AXStaticText" | "AXHeading", _) => 50020, // text
        ("AXToolbar", _) => 50021,
        ("AXHelpTag", _) => 50022, // tool tip
        ("AXOutline", _) => 50023, // tree
        ("AXBrowser" | "AXGrid", _) => 50028, // data grid
        ("AXGroup" | "AXRadioGroup" | "AXLayoutArea" | "AXLayoutItem" | "AXSplitGroup", _) => 50026, // group
        ("AXValueIndicator", _) => 50027,          // thumb
        ("AXCell", _) => 50029,                    // data item
        ("AXWebArea" | "AXDocument", _) => 50030,  // document
        ("AXWindow" | "AXSheet" | "AXDrawer" | "AXApplication", _) => 50032, // window
        ("AXScrollArea", _) => 50033,              // pane
        ("AXTable", _) => 50036,
        ("AXSplitter", _) => 50038, // separator
        _ => 0,
    }
}

/// Whether an item is a password box. Such an item is reported only as "a password box was clicked": not one of its words is read,
/// not even its title.
pub fn is_password(role: &str, subrole: &str) -> bool {
    role == "AXSecureTextField" || subrole == "AXSecureTextField"
}

/// The Mac's modifier bits for a menu item's shortcut (`AXMenuItemCmdModifiers`). Command is held unless "no Command" is set.
const MOD_SHIFT: i64 = 1;
const MOD_OPTION: i64 = 2;
const MOD_CONTROL: i64 = 4;
const MOD_NO_COMMAND: i64 = 8;

/// A menu item's keyboard shortcut in words, such as `Shift+Command+S`, from its key (`AXMenuItemCmdChar`) and modifier bits, in
/// the order the Mac's own menus show them. `None` when the item has no key, or one that is not a plain character (the Mac then
/// shows a symbol that has no plain spelling here).
pub fn shortcut_words(key: &str, modifiers: i64) -> Option<String> {
    let key = key.trim();
    let mut chars = key.chars();
    let first = chars.next()?;
    if chars.next().is_some() || first.is_control() || !first.is_ascii_graphic() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if modifiers & MOD_CONTROL != 0 {
        parts.push("Control".into());
    }
    if modifiers & MOD_OPTION != 0 {
        parts.push("Option".into());
    }
    if modifiers & MOD_SHIFT != 0 {
        parts.push("Shift".into());
    }
    if modifiers & MOD_NO_COMMAND == 0 {
        parts.push("Command".into());
    }
    parts.push(first.to_ascii_uppercase().to_string());
    Some(parts.join("+"))
}

/// The button the Mac's "other mouse button" number means: 2 is the middle button. The back and forward buttons are not watched,
/// as on Windows.
pub fn other_button(number: i64) -> Option<Button> {
    (number == 2).then_some(Button::Middle)
}

/// Whether a click is the second half of a double-click. The Mac itself counts the clicks (with the author's own double-click speed
/// and distance), so a count of 2 or more with the same button as the click before it is one. After a double-click there is no
/// "click before", so the third click of a triple-click is a new step and a fourth is its double, as on Windows.
pub fn is_second_click(click_count: i64, last_button: Option<Button>, button: Button) -> bool {
    click_count >= 2 && last_button == Some(button)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clicks::{climb_to, details_allowed, role_name};

    #[test]
    fn every_mac_role_becomes_a_role_the_app_already_knows() {
        for role in [
            "AXButton", "AXMenuButton", "AXCheckBox", "AXComboBox", "AXPopUpButton", "AXTextField", "AXTextArea", "AXLink", "AXImage",
            "AXRow", "AXList", "AXMenu", "AXMenuBar", "AXMenuItem", "AXMenuBarItem", "AXProgressIndicator", "AXRadioButton", "AXScrollBar",
            "AXSlider", "AXIncrementor", "AXTabGroup", "AXStaticText", "AXToolbar", "AXHelpTag", "AXOutline", "AXGroup", "AXCell",
            "AXWebArea", "AXWindow", "AXSheet", "AXScrollArea", "AXTable", "AXSplitter", "AXSecureTextField", "AXBrowser", "AXValueIndicator",
        ] {
            assert!(role_name(control_type(role, "")).is_some(), "{role} has no role name");
        }
        assert_eq!(control_type("AXSomethingNew", ""), 0);
        assert!(role_name(control_type("AXSomethingNew", "")).is_none(), "an unknown role is not named");
    }

    #[test]
    fn the_role_names_match_what_windows_says_for_the_same_kind_of_item() {
        let name = |role: &str, subrole: &str| role_name(control_type(role, subrole)).unwrap();
        assert_eq!(name("AXButton", ""), "button");
        assert_eq!(name("AXMenuItem", ""), "menu item");
        assert_eq!(name("AXMenuBarItem", ""), "menu item");
        assert_eq!(name("AXPopUpButton", ""), "combo box");
        assert_eq!(name("AXRadioButton", "AXTabButton"), "tab");
        assert_eq!(name("AXRadioButton", ""), "radio button");
        assert_eq!(name("AXTextField", ""), "text box");
        assert_eq!(name("AXTextArea", ""), "text box");
        assert_eq!(name("AXRow", "AXOutlineRow"), "tree item");
        assert_eq!(name("AXRow", "AXTableRow"), "list item");
        assert_eq!(name("AXWebArea", ""), "document");
        assert_eq!(name("AXStaticText", ""), "text");
        assert_eq!(name("AXCheckBox", "AXSwitch"), "check box");
    }

    #[test]
    fn only_buttons_menus_and_the_like_keep_their_names_on_a_mac_too() {
        for role in ["AXButton", "AXCheckBox", "AXPopUpButton", "AXMenuItem", "AXMenuBarItem", "AXMenu", "AXRadioButton", "AXSlider", "AXMenuButton"] {
            assert!(details_allowed(control_type(role, "")), "{role} should keep its name");
        }
        for (role, subrole) in [
            ("AXTextField", ""),
            ("AXTextArea", ""),
            ("AXSecureTextField", ""),
            ("AXRow", ""),
            ("AXCell", ""),
            ("AXLink", ""),
            ("AXRadioButton", "AXTabButton"),
            ("AXWebArea", ""),
            ("AXWindow", ""),
            ("AXStaticText", ""),
            ("AXSomethingNew", ""),
        ] {
            assert!(!details_allowed(control_type(role, subrole)), "{role} {subrole} must not keep its name");
        }
    }

    #[test]
    fn the_words_on_a_mac_button_name_the_button() {
        let chain = [control_type("AXStaticText", ""), control_type("AXGroup", ""), control_type("AXButton", "")];
        assert_eq!(climb_to(&chain), 2);
        let in_a_row = [control_type("AXStaticText", ""), control_type("AXRow", ""), control_type("AXButton", "")];
        assert_eq!(climb_to(&in_a_row), 0, "words in a list row name nothing");
    }

    #[test]
    fn a_password_box_is_known_by_its_role_or_its_subrole() {
        assert!(is_password("AXSecureTextField", ""));
        assert!(is_password("AXTextField", "AXSecureTextField"));
        assert!(!is_password("AXTextField", ""));
        assert!(!is_password("AXButton", "AXCloseButton"));
    }

    #[test]
    fn a_menu_shortcut_is_written_in_the_macs_own_order() {
        assert_eq!(shortcut_words("S", 0).as_deref(), Some("Command+S"));
        assert_eq!(shortcut_words("s", MOD_SHIFT).as_deref(), Some("Shift+Command+S"));
        assert_eq!(shortcut_words("F", MOD_CONTROL | MOD_OPTION).as_deref(), Some("Control+Option+Command+F"));
        assert_eq!(shortcut_words("Q", MOD_NO_COMMAND | MOD_CONTROL).as_deref(), Some("Control+Q"));
        assert_eq!(shortcut_words(",", 0).as_deref(), Some("Command+,"));
        assert_eq!(shortcut_words("", 0), None, "no key");
        assert_eq!(shortcut_words("\u{F700}", 0), None, "an arrow key, shown on a Mac as a symbol");
        assert_eq!(shortcut_words("AB", 0), None);
    }

    #[test]
    fn the_middle_button_is_watched_and_the_side_buttons_are_not() {
        assert_eq!(other_button(2), Some(Button::Middle));
        assert_eq!(other_button(3), None);
        assert_eq!(other_button(4), None);
    }

    #[test]
    fn the_macs_own_click_count_says_which_click_is_a_double_click() {
        assert!(is_second_click(2, Some(Button::Left), Button::Left));
        assert!(!is_second_click(1, Some(Button::Left), Button::Left), "a single click");
        assert!(!is_second_click(2, Some(Button::Right), Button::Left), "another button");
        assert!(!is_second_click(3, None, Button::Left), "the third click of a triple-click is a new step");
        assert!(is_second_click(4, Some(Button::Left), Button::Left), "and the fourth is its double");
    }
}
