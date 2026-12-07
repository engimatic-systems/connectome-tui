use serde_json::Value;
use std::{
    io::ErrorKind,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::Duration,
};
use tungstenite::{Message, stream::MaybeTlsStream};

pub enum Event {
    Open(SyncSender<Value>),
    Frame(Value),
    Closed(String),
}

pub fn listen(endpoint: String) -> Receiver<Event> {
    let (events, input) = mpsc::sync_channel(128);
    thread::spawn(move || {
        loop {
            if let Err(e) = session(&endpoint, &events)
                && events.send(Event::Closed(e.to_string())).is_err()
            {
                return;
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
    input
}

fn session(endpoint: &str, events: &SyncSender<Event>) -> Result<(), Box<dyn std::error::Error>> {
    let (mut socket, _) = tungstenite::connect(endpoint)?;
    let MaybeTlsStream::Plain(stream) = socket.get_mut() else {
        return Err("expected ws endpoint".into());
    };
    stream.set_read_timeout(Some(Duration::from_millis(20)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    let (send, outbox) = mpsc::sync_channel::<Value>(16);
    events.send(Event::Open(send))?;
    // Each connection owns its outbox. A failed send has ambiguous delivery,
    // so nothing crosses the socket boundary on reconnect.
    loop {
        for frame in outbox.try_iter() {
            socket.send(Message::text(frame.to_string()))?;
        }
        match socket.read() {
            Ok(Message::Text(text)) => events.send(Event::Frame(serde_json::from_str(&text)?))?,
            Ok(Message::Close(_)) => return Err("host closed connection".into()),
            Ok(Message::Ping(_)) => socket.flush()?,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.into()),
        }
    }
}
