use keyloom_ffi::{
    EditErrorKind, FfiBlankBinding, FfiDirectiveKind, FfiHistoryStep, FfiLetterLayout,
    FfiModifierOutcome, FfiModifierStyle, KeyloomError, KeymapSession, PhysicalLayoutHandle,
    action_for_binding, bundled_mouse_keymap, bundled_stock_keymap, key_label, modifier_list,
    search_actions,
};

#[test]
fn session_round_trip_splice_undo_redo_and_save() {
    let original = bundled_stock_keymap();
    let session = KeymapSession::parse(&original).expect("parse stock keymap");
    assert!(!session.has_unsaved_changes());
    assert_eq!(session.layers().len(), 8);
    assert_eq!(session.layers()[0].display_name.as_deref(), Some("Base"));
    assert!(session.layers()[4].is_reserved);
    assert_eq!(session.binding(0, 0).as_deref(), Some("&kp EQUAL"));
    assert_eq!(session.layer_bindings(0).len(), 76);
    assert!(session.matches_layout_len(76));
    assert!(
        session
            .directives()
            .iter()
            .any(|d| d.kind == FfiDirectiveKind::Include && d.text.contains("behaviors.dtsi"))
    );

    let changed = session
        .replace_binding(0, 0, "&kp Q")
        .expect("splice binding");
    assert!(changed);
    assert!(session.has_unsaved_changes());
    assert_eq!(session.binding(0, 0).as_deref(), Some("&kp Q"));
    assert_eq!(session.undo_available(), 1);
    assert_eq!(session.redo_available(), 0);

    // Byte-for-byte preservation outside the spliced binding.
    let edited = session.source();
    assert!(edited.contains("#include <behaviors.dtsi>"));
    assert!(edited.contains("#include \"macros.dtsi\""));
    assert!(edited.contains("homerow_mods"));

    assert_eq!(session.undo().expect("undo"), FfiHistoryStep::Restored);
    assert_eq!(session.source(), original);
    assert!(!session.has_unsaved_changes());
    assert_eq!(session.undo().expect("undo at end"), FfiHistoryStep::End);

    assert_eq!(session.redo().expect("redo"), FfiHistoryStep::Restored);
    assert_eq!(session.binding(0, 0).as_deref(), Some("&kp Q"));
    session.mark_saved();
    assert!(!session.has_unsaved_changes());
    assert_eq!(session.source_bytes(), edited.as_bytes());
}

#[test]
fn session_rejects_invalid_bindings_without_mutating_bytes() {
    let original = bundled_stock_keymap();
    let session = KeymapSession::parse(&original).expect("parse stock");
    let err = session
        .replace_binding(0, 0, "nope;")
        .expect_err("must reject invalid binding");
    assert!(matches!(
        err,
        KeyloomError::Edit {
            kind: EditErrorKind::Rejected,
            ..
        }
    ));
    assert_eq!(session.source(), original);
    assert_eq!(session.undo_available(), 0);
}

#[test]
fn session_modifiers_layers_and_quick_previews() {
    let session = KeymapSession::parse(&bundled_stock_keymap()).expect("parse stock");
    let layout = PhysicalLayoutHandle::bundled_adv360().expect("bundled layout");
    assert_eq!(layout.key_count(), 76);
    let extent = layout.extent();
    assert!(extent.width > 17.0);
    assert!(extent.height > 6.0);
    let first = &layout.keys()[0];
    assert_eq!(layout.hit_test(first.center_x, first.center_y), Some(0));

    // Modifier row on Q (index 15).
    assert_eq!(session.binding(0, 15).as_deref(), Some("&kp Q"));
    let outcome = session
        .apply_modifier(0, 15, vec![0], FfiModifierStyle::Tap)
        .expect("apply left shift tap");
    assert_eq!(outcome, FfiModifierOutcome::Wrote { note: None });
    assert_eq!(session.binding(0, 15).as_deref(), Some("&kp LS(Q)"));
    assert_eq!(session.undo().expect("undo"), FfiHistoryStep::Restored);

    // Fill reserved layer 4, rename, clear to transparent, undo all three.
    let fill_notice = session.fill_layer(4, 0).expect("fill layer 4");
    assert!(!fill_notice.reachable_from_base);
    assert!(fill_notice.warning.is_some());
    session.rename_layer(4, "Nav").expect("rename layer 4");
    assert_eq!(session.layers()[4].display_name.as_deref(), Some("Nav"));
    let _ = session
        .clear_layer(4, FfiBlankBinding::Trans)
        .expect("clear layer 4");
    assert_eq!(session.binding(4, 0).as_deref(), Some("&trans"));

    assert_eq!(
        session.undo().expect("undo clear"),
        FfiHistoryStep::Restored
    );
    assert_eq!(
        session.undo().expect("undo rename"),
        FfiHistoryStep::Restored
    );
    assert_eq!(session.undo().expect("undo fill"), FfiHistoryStep::Restored);
    assert!(session.layers()[4].is_reserved);

    // Quick layout previews & apply.
    assert!(session.function_row_available());
    let colemak = session
        .preview_letters(&layout, 0, FfiLetterLayout::Colemak)
        .expect("preview colemak");
    assert_ne!(colemak.changes.len(), 0);
    assert!(session.apply_quick(0, &colemak).expect("apply colemak"));
    assert_eq!(
        session.undo().expect("undo colemak"),
        FfiHistoryStep::Restored
    );

    let alt_gui = session.preview_alt_gui(0).expect("preview alt/gui");
    assert_ne!(alt_gui.changes.len(), 0);
    let fn_row = session.preview_function_row(0).expect("preview fn row");
    assert_ne!(fn_row.changes.len(), 0);
    let trans = session.preview_transparent(1).expect("preview trans");
    assert_ne!(trans.changes.len(), 0);
}

#[test]
fn catalog_labels_modifiers_and_mouse_fixture() {
    assert_eq!(key_label("&kp EQUAL"), "=");
    assert_eq!(key_label("&msc MOVE_X(-64)"), "X-64");
    assert_eq!(modifier_list().len(), 8);
    assert_eq!(
        action_for_binding("&kp BSPC")
            .expect("backspace action")
            .title,
        "Backspace"
    );
    let results = search_actions("equals");
    assert_ne!(results.len(), 0);
    assert_eq!(results[0].binding, "&kp EQUAL");

    let mouse =
        KeymapSession::parse_bytes(bundled_mouse_keymap().as_bytes()).expect("parse mouse keymap");
    assert!(mouse.matches_layout_len(76));
}
