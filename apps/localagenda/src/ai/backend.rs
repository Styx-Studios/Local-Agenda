//! The seam to the network. [`LiveBackend`] is the suite's client (`local-ai`): the user's own
//! connection and key, the OpenAI-compatible wire format. The app never talks HTTP itself, and the
//! tests answer through the same [`Backend`] trait, so no test opens a socket.

use local_ai::{Connection, Msg};

/// What the chat needs from a model: one answer, and the provider's model list.
pub trait Backend: Send + Sync {
    /// Sends `history` and returns the whole answer (`on_delta` receives the pieces as they come).
    fn stream(&self, connection: &Connection, history: &[Msg], on_delta: &mut dyn FnMut(&str)) -> Result<String, String>;

    /// The provider's models, for the connections form.
    fn models(&self, connection: &Connection, key: &str) -> Result<Vec<String>, String>;
}

/// The suite's client under this app's identity (its config folder and keychain service).
pub struct LiveBackend {
    pub app: local_ai::App,
}

impl Backend for LiveBackend {
    fn stream(&self, connection: &Connection, history: &[Msg], on_delta: &mut dyn FnMut(&str)) -> Result<String, String> {
        local_ai::chat_stream(&self.app, connection, history, on_delta)
    }

    fn models(&self, connection: &Connection, key: &str) -> Result<Vec<String>, String> {
        // The form's key for this request only; a blank field uses the saved key when it may go to
        // this address. Nothing is written to the keychain.
        let key = connection.key_for_models(&self.app, key)?;
        local_ai::list_models_with_key(&self.app, connection, &key)
    }
}

/// A backend that answers from a list of canned answers, one per call, and records what it was
/// sent: what the UI tests use.
#[cfg(test)]
pub struct Canned {
    answers: std::sync::Mutex<std::collections::VecDeque<String>>,
    pub seen: std::sync::Mutex<Vec<Vec<Msg>>>,
}

#[cfg(test)]
impl Canned {
    pub fn new(answers: &[&str]) -> Self {
        Self { answers: std::sync::Mutex::new(answers.iter().map(|a| a.to_string()).collect()), seen: std::sync::Mutex::new(Vec::new()) }
    }

    pub fn calls(&self) -> Vec<Vec<Msg>> {
        self.seen.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
impl Backend for Canned {
    fn stream(&self, _: &Connection, history: &[Msg], on_delta: &mut dyn FnMut(&str)) -> Result<String, String> {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(history.to_vec());
        }
        let answer = self.answers.lock().ok().and_then(|mut a| a.pop_front()).ok_or("no canned answer left")?;
        on_delta(&answer);
        Ok(answer)
    }

    fn models(&self, _: &Connection, _: &str) -> Result<Vec<String>, String> {
        Ok(vec!["canned-model".into()])
    }
}
