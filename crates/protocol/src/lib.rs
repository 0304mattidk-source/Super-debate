use serde::{Deserialize, Serialize};

pub const MESSAGE_TTL_SECONDS: i64 = 24 * 60 * 60;
pub const MAX_MESSAGE_LENGTH: usize = 4_000;
pub const MAX_GROUP_MEMBERS: usize = 20;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Direct,
    Group,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReactionSummary {
    pub emoji: String,
    pub users: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub author: String,
    pub content: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub edited_at: Option<i64>,
    #[serde(default)]
    pub reactions: Vec<ReactionSummary>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Room {
    pub id: String,
    pub kind: RoomKind,
    pub name: Option<String>,
    pub members: Vec<String>,
    pub messages: Vec<Message>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bootstrap {
    pub username: String,
    pub created_at: i64,
    #[serde(default)]
    pub is_admin: bool,
    pub friends: Vec<String>,
    pub incoming_requests: Vec<String>,
    pub outgoing_requests: Vec<String>,
    pub rooms: Vec<Room>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthResponse {
    pub token: String,
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiErrorBody {
    pub error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    Refresh,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignUpRequest {
    pub username: String,
    pub password: String,
    pub invite_code: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FriendRequestBody {
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FriendDecisionBody {
    pub username: String,
    pub accept: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateGroupBody {
    pub name: String,
    pub members: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateMessageBody {
    pub content: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditMessageBody {
    pub content: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToggleReactionBody {
    pub emoji: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_is_exactly_one_day() {
        assert_eq!(MESSAGE_TTL_SECONDS, 86_400);
    }

    #[test]
    fn realtime_event_has_a_stable_wire_format() {
        let event = ServerEvent::Refresh;
        let json = serde_json::to_string(&event).expect("serialize event");
        assert_eq!(json, r#"{"type":"refresh"}"#);
    }
}
