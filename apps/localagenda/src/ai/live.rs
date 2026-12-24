//! The real [`Backend`]: the suite's client (`local-ai`) under this app's identity, with the user's own connection
//! and key. The network, the keychain and the connections file are reached here only, and this file is not compiled
//! in the tests.

use local_ai::{Connection, Msg};

use super::backend::Backend;

/// The identity the connections file and the keychain entries belong to.
const APP: local_ai::App = local_ai::App { id: "LocalAgenda", url: "https://github.com/Styx-Studios/Local-Agenda" };

pub struct LiveBackend;

impl Backend for LiveBackend {
    fn stream(&self, connection: &Connection, history: &[Msg], on_delta: &mut dyn FnMut(&str)) -> Result<String, String> {
        local_ai::chat_stream(&APP, connection, history, on_delta)
    }

    fn models(&self, connection: &Connection, key: &str) -> Result<Vec<String>, String> {
        // The form's key for this request only; a blank field uses the saved key when it may go to
        // this address. Nothing is written to the keychain.
        let key = connection.key_for_models(&APP, key)?;
        local_ai::list_models_with_key(&APP, connection, &key)
    }

    fn connections(&self) -> Result<Vec<Connection>, String> {
        Connection::load_all(&APP)
    }

    fn save(&self, connection: &Connection, key: &str) -> Result<(), String> {
        connection.set_key(&APP, key)?;
        Connection::save_all(&APP, std::slice::from_ref(connection))
    }
}
