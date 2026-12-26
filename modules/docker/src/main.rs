//! How many Docker containers run: the icon and the count in Docker's blue, or the dimmed icon alone. On macOS a
//! click opens the dashboard.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use module::{counted, Block, Color, Level, Module};
use serde_json::Value;

const DOCKER: char = '\u{f21f}'; // nf-fa docker; the nf-md one is drawn small
const BLUE: Level = Level::Tint(Color::Rgb(0x2496ed));

struct Docker(String);

impl Docker {
    /// The Docker API's list of running containers; None while the daemon is down.
    fn containers(&self) -> Option<usize> {
        let mut socket = UnixStream::connect(&self.0).ok()?;
        socket.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        socket.write_all(b"GET /containers/json HTTP/1.0\r\n\r\n").ok()?;
        let mut response = String::new();
        socket.read_to_string(&mut response).ok()?;
        count(&response)
    }
}

fn count(response: &str) -> Option<usize> {
    let body: Value = serde_json::from_str(response.split_once("\r\n\r\n")?.1).ok()?;
    Some(body.as_array()?.len())
}

impl Module for Docker {
    fn blocks(&mut self) -> Vec<Block> {
        // The whale is wider than its two cells, so it gets a space more after it.
        counted(format!("{DOCKER} "), &[(self.containers().unwrap_or(0).to_string(), BLUE)])
    }

    /// Docker.app is the engine; its dashboard window is this app inside it.
    fn click(&mut self, _: &str) {
        if cfg!(target_os = "macos") {
            module::spawn("open", &["/Applications/Docker.app/Contents/MacOS/Docker Desktop.app"]);
        }
    }
}

fn main() {
    let (dir, socket) =
        if cfg!(target_os = "macos") { ("HOME", ".docker/run/docker.sock") } else { ("XDG_RUNTIME_DIR", "docker.sock") };
    module::run(Docker(format!("{}/{socket}", std::env::var(dir).unwrap_or_default())), Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containers_in_response() {
        let ok = "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n";
        assert_eq!(count(&format!("{ok}[]\n")), Some(0));
        assert_eq!(count(&format!(r#"{ok}[{{"Id":"a","State":"running"}},{{"Id":"b","State":"running"}}]"#)), Some(2));
        assert_eq!(count("HTTP/1.0 500 Internal Server Error\r\n\r\n{\"message\":\"x\"}"), None);
    }
}
