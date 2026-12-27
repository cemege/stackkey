use std::{
    io::Read,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::Duration,
};

/// The text that a script wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    /// The end of the standard output.
    pub stdout: String,
    /// The end of the standard error output.
    pub stderr: String,
    /// The script wrote more text than StackKey keeps.
    pub cut: bool,
}

impl Output {
    /// Maximum size of each of the two texts, in bytes.
    pub const LIMIT: usize = 32 * 1024;
}

/// The last bytes of a stream.
#[derive(Debug, Default)]
struct Tail {
    bytes: Vec<u8>,
    cut: bool,
}

impl Tail {
    fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        let excess = self.bytes.len().saturating_sub(Output::LIMIT);
        if excess > 0 {
            self.bytes.drain(..excess);
            self.cut = true;
        }
    }

    fn text(&self) -> String {
        let mut bytes = self.bytes.as_slice();
        if self.cut {
            // Remove the remains of a character that the cut divided.
            while let [first, rest @ ..] = bytes
                && first & 0b1100_0000 == 0b1000_0000
            {
                bytes = rest;
            }
        }
        String::from_utf8_lossy(bytes).replace("\r\n", "\n")
    }
}

/// Reads a stream in the background, until its end.
#[derive(Debug)]
pub(crate) struct Collector {
    tail: Arc<Mutex<Tail>>,
    end: mpsc::Receiver<()>,
}

impl Collector {
    pub(crate) fn start(mut stream: impl Read + Send + 'static) -> Self {
        let tail = Arc::new(Mutex::new(Tail::default()));
        let (sender, end) = mpsc::channel();
        let shared = Arc::clone(&tail);
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            // Continue after the limit. If not, the pipe becomes full and the
            // script stops at its next output.
            while let Ok(count @ 1..) = stream.read(&mut buffer) {
                lock(&shared).push(&buffer[..count]);
            }
            drop(sender);
        });
        Self { tail, end }
    }

    /// Returns the text and if a part of it is missing. Waits for the end of
    /// the stream, but not longer than `patience`: a background program that
    /// the script started can keep the stream open.
    pub(crate) fn finish(&self, patience: Duration) -> (String, bool) {
        // The channel has no messages. It closes at the end of the stream.
        let _ = self.end.recv_timeout(patience);
        let tail = lock(&self.tail);
        (tail.text(), tail.cut)
    }
}

fn lock(tail: &Mutex<Tail>) -> MutexGuard<'_, Tail> {
    tail.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_end_of_a_long_text_stays() {
        let mut tail = Tail::default();
        tail.push("é".repeat(Output::LIMIT).as_bytes());
        tail.push(b"end");
        let text = tail.text();
        assert!(tail.cut);
        assert!(text.len() <= Output::LIMIT);
        assert!(text.ends_with("éend"));
        assert!(!text.contains('\u{fffd}'));
    }

    #[test]
    fn a_short_text_stays_complete() {
        let collector = Collector::start(&b"one\r\ntwo\n"[..]);
        let result = collector.finish(Duration::from_secs(10));
        assert_eq!(result, ("one\ntwo\n".into(), false));
    }
}
