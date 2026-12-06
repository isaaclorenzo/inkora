#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    let v: String = c.query_row("select sqlite_version()", [], |r| r.get(0)).unwrap();
    println!("sqlite {v}");
}
