//! A local-only fixture for the optional stress test. No browsing data is served.
use std::{
    io::{Read, Write},
    net::TcpListener,
};
pub fn script() -> String {
    let port = serve();
    include_str!("stress.js").replace("PORT", &port.to_string())
}
pub fn serve() -> u16 {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut conn in server.incoming().flatten() {
            std::thread::spawn(move || {
                let _ = conn.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                let mut buf = [0; 1024];
                if conn.read(&mut buf).unwrap_or(0) == 0 {
                    return;
                }
                let body = if buf.starts_with(b"GET /load ") {
                    r#"<!doctype html><title>Load test</title><p>Local test</p><script>
                    window.block=new Uint8Array(96*1024*1024).fill(42);
                    setInterval(()=>{let end=performance.now()+4;while(performance.now()<end){}},40)
                    </script>"#
                } else {
                    r#"<!doctype html><meta charset=utf-8><title>Fixture</title><p>Local test</p><script>window.block=new Uint8Array(1024*1024).fill(42);document.title="Page "+location.pathname.slice(1)</script>"#
                };
                let _ = write!(
                    conn,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    port
}
