//! Headless multiplayer server: the `sim` crate behind a WebSocket listener.
//!
//! One thread ticks the simulation at 120 Hz. Each connection gets a thread
//! that forwards decoded client messages to the sim thread and writes back
//! whatever the sim queued for that client.
//!
//! Usage: `phoenix-server [bind-address]` (default `0.0.0.0:9001`, or the
//! `PHOENIX_BIND` environment variable).

use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use phoenix_protocol::{ClientMsg, ServerMsg, decode, encode};
use phoenix_sim::{ClientId, Server, TICK_DT, first_flight};
use tungstenite::{Message, accept};

/// Ticks between snapshots: 120 Hz / 4 = 30 snapshots per second (a first
/// guess; snapshot rate is an open question in ARCHITECTURE.md).
const SNAPSHOT_INTERVAL: u64 = 4;

enum ToSim {
    Connected(Sender<ServerMsg>, Sender<ClientId>),
    Msg(ClientId, ClientMsg),
    Gone(ClientId),
}

fn main() {
    let bind = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("PHOENIX_BIND").ok())
        .unwrap_or_else(|| "0.0.0.0:9001".to_string());
    let listener = TcpListener::bind(&bind).unwrap_or_else(|e| panic!("cannot bind {bind}: {e}"));
    println!("phoenix-server listening on ws://{bind}");

    let (to_sim, from_conns) = mpsc::channel();
    thread::spawn(move || run_sim(from_conns));

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let to_sim = to_sim.clone();
                thread::spawn(move || {
                    if let Err(e) = serve(stream, to_sim) {
                        eprintln!("connection ended: {e}");
                    }
                });
            }
            Err(e) => eprintln!("accept failed: {e}"),
        }
    }
}

fn run_sim(inbox: Receiver<ToSim>) {
    let mut server = Server::new(first_flight(), SNAPSHOT_INTERVAL);
    let mut outboxes: Vec<(ClientId, Sender<ServerMsg>)> = Vec::new();
    let tick = Duration::from_secs_f64(TICK_DT);
    let mut next = Instant::now();
    loop {
        while let Ok(msg) = inbox.try_recv() {
            match msg {
                ToSim::Connected(out, reply) => {
                    let id = server.connect();
                    outboxes.push((id, out));
                    let _ = reply.send(id);
                }
                ToSim::Msg(id, msg) => server.handle(id, msg),
                ToSim::Gone(id) => {
                    server.disconnect(id);
                    outboxes.retain(|(c, _)| *c != id);
                }
            }
        }
        server.tick();
        for (id, out) in &outboxes {
            for msg in server.take_outbox(*id) {
                let _ = out.send(msg);
            }
        }
        next += tick;
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else {
            next = now; // Fell behind; don't try to catch up in a burst.
        }
    }
}

fn serve(stream: TcpStream, to_sim: Sender<ToSim>) -> Result<(), Box<dyn std::error::Error>> {
    stream.set_nodelay(true)?;
    let mut ws = accept(stream)?;
    ws.get_ref().set_read_timeout(Some(Duration::from_millis(2)))?;

    let (out_tx, out_rx) = mpsc::channel();
    let (id_tx, id_rx) = mpsc::channel();
    to_sim.send(ToSim::Connected(out_tx, id_tx))?;
    let id = id_rx.recv()?;

    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        loop {
            match ws.read() {
                Ok(Message::Text(text)) => match decode::<ClientMsg>(&text) {
                    Ok(msg) => to_sim.send(ToSim::Msg(id, msg))?,
                    Err(e) => eprintln!("client {id}: bad message: {e}"),
                },
                Ok(Message::Close(_)) => return Ok(()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => return Err(e.into()),
            }
            while let Ok(msg) = out_rx.try_recv() {
                ws.send(Message::text(encode(&msg)))?;
            }
        }
    })();
    let _ = to_sim.send(ToSim::Gone(id));
    result
}
