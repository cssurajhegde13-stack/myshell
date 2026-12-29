//! `pane <window> <tint in hex, 0 for none> [library]`: try the glass on one folder window.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (h, look) = (a[1].parse().unwrap(), usize::from_str_radix(&a[2], 16).unwrap());
    let lib = a.get(3).map(Into::into).or_else(smooth_platform::pane::file).expect("the library");
    println!("{:?}", smooth_platform::pane::set(&lib, h, look));
}
