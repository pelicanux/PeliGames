//! Read-only connection shared by polling tasks; no system configuration is modified.
use peligames_core::openrgb::Client;
pub use peligames_core::openrgb::{Device, Zone};
use std::sync::{Arc, Mutex};
#[derive(Clone, Default)]
pub struct Connection(Arc<Mutex<Option<(u16, Client)>>>);
impl Connection {
    pub fn read(&self, port: u16) -> Result<Vec<Device>, String> {
        let mut slot = self.0.lock().map_err(|e| e.to_string())?;
        let result = (|| {
            if slot.as_ref().is_none_or(|(p, _)| *p != port) {
                *slot = None;
                *slot = Some((port, Client::connect(port)?));
            }
            slot.as_mut().unwrap().1.devices()
        })();
        if result.is_err() {
            *slot = None;
        }
        result
    }
    pub fn disconnect(&self) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::Duration,
    };
    #[test]
    fn sdk_connection_negotiates_and_reads_without_writing_leds() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut commands = vec![];
            loop {
                let mut h = [0; 16];
                if socket.read_exact(&mut h).is_err() {
                    break;
                }
                assert_eq!(&h[..4], b"ORGB");
                let id = u32::from_le_bytes(h[8..12].try_into().unwrap());
                let len = u32::from_le_bytes(h[12..16].try_into().unwrap());
                assert!(len < 1024);
                let mut body = vec![0; len as usize];
                socket.read_exact(&mut body).unwrap();
                commands.push(id);
                let reply = match id {
                    40 => Some(1u32),
                    0 => Some(0u32),
                    50 => None,
                    _ => panic!("unexpected mutating SDK command {id}"),
                };
                if let Some(value) = reply {
                    h[12..16].copy_from_slice(&4u32.to_le_bytes());
                    socket.write_all(&h).unwrap();
                    socket.write_all(&value.to_le_bytes()).unwrap();
                }
            }
            commands
        });
        let connection = Connection::default();
        assert!(connection.read(port).unwrap().is_empty());
        connection.disconnect();
        assert_eq!(worker.join().unwrap(), vec![40, 50, 0]);
    }
}
