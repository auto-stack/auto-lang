#[test]
fn old_and_new_paths_share_types_and_runtime_state() {
    let list: a2r_std::List<String> = auto_native_std::List::new();
    list.push("文档".to_owned());
    let native: auto_native_std::List<String> = list;
    assert_eq!(native.get(0).as_deref(), Some("文档"));
    let previous = a2r_std::http::last_status();
    a2r_std::http::set_last_status(201);
    assert_eq!(auto_native_std::http::last_status(), 201);
    auto_native_std::http::set_last_status(previous);
    assert_eq!(a2r_std::http::last_status(), previous);
}
