// Stands in for both programs until they are on main: the name of the file decides which one it is. It stores the text as it comes and protects nothing.
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::time::Duration;

fn wait(what: impl Fn() -> bool) -> bool {
    (0..100).any(|_| what() || { std::thread::sleep(Duration::from_millis(100)); false })
}

fn serve(folder: &Path, socket: &Path) {
    if !folder.join("data").is_dir() { exit(4); }
    let _ = std::fs::remove_file(socket);
    for peer in UnixListener::bind(socket).unwrap().incoming() {
        let mut order = String::new();
        if peer.unwrap().read_to_string(&mut order).is_ok() && order == "stop" { break; }
    }
    std::fs::remove_file(socket).unwrap();
}

fn start(program: &Path, socket: &Path) {
    if UnixStream::connect(socket).is_ok() { return; }
    Command::new(program.with_file_name("kexatd")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    if !wait(|| UnixStream::connect(socket).is_ok()) { eprintln!("kexatd does not answer"); exit(1); }
}

fn main() {
    let program = std::env::current_exe().unwrap();
    let folder = PathBuf::from(std::env::var_os("HOME").unwrap()).join("kexat-demo");
    let (data, socket) = (folder.join("data"), folder.join("socket"));
    if program.ends_with("kexatd") { return serve(&folder, &socket); }
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["setup"] => { std::fs::create_dir_all(&data).unwrap(); start(&program, &socket); }
        ["start"] => start(&program, &socket),
        ["stop"] => if let Ok(mut peer) = UnixStream::connect(&socket) {
            peer.write_all(b"stop").unwrap();
            drop(peer);
            if !wait(|| !socket.exists()) { exit(1); }
        },
        ["list"] => { start(&program, &socket); for entry in std::fs::read_dir(&data).unwrap() { println!("{:?}", entry.unwrap().file_name()); } }
        ["add", name, ..] => { let mut text = String::new(); std::io::stdin().read_to_string(&mut text).unwrap(); std::fs::write(data.join(name), text).unwrap(); }
        ["get", name] => print!("{}", std::fs::read_to_string(data.join(name)).unwrap()),
        _ => exit(2),
    }
}
