use std::{collections::HashMap, sync::Arc};
use tokio::sync::{RwLock, broadcast};
use super_debate_protocol::ServerEvent;

#[derive(Clone, Default)]
pub struct Hub {
    channels: Arc<RwLock<HashMap<String, broadcast::Sender<ServerEvent>>>>,
}

impl Hub {
    pub async fn subscribe(&self, username: &str) -> broadcast::Receiver<ServerEvent> {
        let mut channels = self.channels.write().await;
        let sender = channels.entry(username.to_owned()).or_insert_with(|| {
            let (sender, _) = broadcast::channel(128);
            sender
        });
        sender.subscribe()
    }

    pub async fn notify(&self, username: &str) {
        let channels = self.channels.read().await;
        if let Some(sender) = channels.get(username) {
            let _ = sender.send(ServerEvent::Refresh);
        }
    }

    pub async fn notify_many<I, S>(&self, usernames: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut seen = std::collections::HashSet::new();
        let channels = self.channels.read().await;
        for username in usernames {
            let key = username.as_ref();
            if seen.insert(key.to_owned()) {
                if let Some(sender) = channels.get(key) {
                    let _ = sender.send(ServerEvent::Refresh);
                }
            }
        }
    }
}
