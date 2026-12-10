use std::collections::HashMap;
use axum::{Json, extract::{Path, State}, http::{HeaderMap, StatusCode}};
use sqlx::{FromRow, PgPool};
use super_debate_protocol::{
    Bootstrap, CreateGroupBody, CreateMessageBody, EditMessageBody, FriendDecisionBody,
    FriendRequestBody, MAX_GROUP_MEMBERS, MAX_MESSAGE_LENGTH, MESSAGE_TTL_SECONDS,
    Message, ReactionSummary, Room, RoomKind, ToggleReactionBody,
};
use crate::{auth, error::ApiError, state::AppState};

#[derive(FromRow)]
struct RoomRow {
    id: String,
    kind: String,
    name: Option<String>,
    created_at: i64,
}

#[derive(FromRow)]
struct MessageRow {
    id: String,
    author: String,
    content: String,
    created_at: i64,
    expires_at: i64,
    edited_at: Option<i64>,
}

#[derive(FromRow)]
struct ReactionRow {
    message_id: String,
    emoji: String,
    users: Vec<String>,
}

#[derive(FromRow)]
struct MessageOwner {
    room_id: String,
    author: String,
}

fn pair(a: &str, b: &str) -> (String, String) {
    if a < b { (a.to_owned(), b.to_owned()) } else { (b.to_owned(), a.to_owned()) }
}

async fn room_members(db: &PgPool, room_id: &str) -> Result<Vec<String>, ApiError> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT username FROM room_members WHERE room_id = $1 ORDER BY username",
    )
    .bind(room_id)
    .fetch_all(db)
    .await?)
}

async fn room_exists_for_user(db: &PgPool, room_id: &str, username: &str) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM room_members WHERE room_id = $1 AND username = $2)",
    )
    .bind(room_id)
    .bind(username)
    .fetch_one(db)
    .await?)
}

async fn notify_room(state: &AppState, room_id: &str) -> Result<(), ApiError> {
    let members = room_members(&state.db, room_id).await?;
    state.hub.notify_many(members).await;
    Ok(())
}

async fn fetch_messages(db: &PgPool, room_id: &str) -> Result<Vec<Message>, ApiError> {
    let now = auth::now();
    let rows = sqlx::query_as::<_, MessageRow>(
        "SELECT id, author, content, created_at, expires_at, edited_at \
         FROM messages WHERE room_id = $1 AND expires_at > $2 \
         ORDER BY created_at DESC LIMIT 50",
    )
    .bind(room_id)
    .bind(now)
    .fetch_all(db)
    .await?;

    let ids: Vec<String> = rows.iter().map(|message| message.id.clone()).collect();
    let mut reactions_by_message: HashMap<String, Vec<ReactionSummary>> = HashMap::new();
    if !ids.is_empty() {
        let reactions = sqlx::query_as::<_, ReactionRow>(
            "SELECT message_id, emoji, array_agg(username ORDER BY username) AS users \
             FROM reactions WHERE message_id = ANY($1) GROUP BY message_id, emoji",
        )
        .bind(&ids)
        .fetch_all(db)
        .await?;
        for reaction in reactions {
            reactions_by_message
                .entry(reaction.message_id)
                .or_default()
                .push(ReactionSummary { emoji: reaction.emoji, users: reaction.users });
        }
    }

    let mut messages: Vec<Message> = rows
        .into_iter()
        .map(|row| Message {
            id: row.id.clone(),
            author: row.author,
            content: row.content,
            created_at: row.created_at,
            expires_at: row.expires_at,
            edited_at: row.edited_at,
            reactions: reactions_by_message.remove(&row.id).unwrap_or_default(),
        })
        .collect();
    messages.reverse();
    Ok(messages)
}

pub async fn bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Bootstrap>, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let created_at = sqlx::query_scalar::<_, i64>("SELECT created_at FROM users WHERE username = $1")
        .bind(&username)
        .fetch_one(&state.db)
        .await?;

    let friends = sqlx::query_scalar::<_, String>(
        "SELECT CASE WHEN user_a = $1 THEN user_b ELSE user_a END \
         FROM friendships WHERE accepted = TRUE AND (user_a = $1 OR user_b = $1) \
         ORDER BY user_a, user_b",
    )
    .bind(&username)
    .fetch_all(&state.db)
    .await?;

    let incoming_requests = sqlx::query_scalar::<_, String>(
        "SELECT requested_by FROM friendships WHERE accepted = FALSE \
         AND (user_a = $1 OR user_b = $1) AND requested_by <> $1 ORDER BY created_at",
    )
    .bind(&username)
    .fetch_all(&state.db)
    .await?;

    let outgoing_requests = sqlx::query_scalar::<_, String>(
        "SELECT CASE WHEN user_a = $1 THEN user_b ELSE user_a END \
         FROM friendships WHERE accepted = FALSE AND requested_by = $1 ORDER BY created_at",
    )
    .bind(&username)
    .fetch_all(&state.db)
    .await?;

    let room_rows = sqlx::query_as::<_, RoomRow>(
        "SELECT r.id, r.kind, r.name, r.created_at FROM rooms r \
         INNER JOIN room_members mine ON mine.room_id = r.id \
         WHERE mine.username = $1 ORDER BY r.created_at DESC",
    )
    .bind(&username)
    .fetch_all(&state.db)
    .await?;

    let mut rooms = Vec::with_capacity(room_rows.len());
    for row in room_rows {
        let members = room_members(&state.db, &row.id).await?;
        let messages = fetch_messages(&state.db, &row.id).await?;
        rooms.push(Room {
            id: row.id,
            kind: if row.kind == "group" { RoomKind::Group } else { RoomKind::Direct },
            name: row.name,
            members,
            messages,
            created_at: row.created_at,
        });
    }

    let is_admin = state.admins.contains(&username);
    Ok(Json(Bootstrap { username, created_at, is_admin, friends, incoming_requests, outgoing_requests, rooms }))
}

pub async fn request_friend(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<FriendRequestBody>,
) -> Result<StatusCode, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let target = payload.username.trim().to_ascii_lowercase();
    if target == username || target.is_empty() {
        return Err(ApiError::bad_request("Du kan ikke sende en anmodning til dig selv."));
    }
    let user_exists = sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users WHERE username = $1)")
        .bind(&target)
        .fetch_one(&state.db)
        .await?;
    if !user_exists {
        return Err(ApiError::not_found("Brugeren findes ikke."));
    }
    let (a, b) = pair(&username, &target);
    let current = sqlx::query_as::<_, (String, bool)>(
        "SELECT requested_by, accepted FROM friendships WHERE user_a = $1 AND user_b = $2",
    )
    .bind(&a)
    .bind(&b)
    .fetch_optional(&state.db)
    .await?;
    if let Some((_, true)) = current {
        return Err(ApiError::conflict("I er allerede venner."));
    }
    if current.is_some() {
        return Err(ApiError::conflict("Der findes allerede en venneanmodning mellem jer."));
    }
    sqlx::query("INSERT INTO friendships (user_a, user_b, requested_by, accepted, created_at) VALUES ($1, $2, $3, FALSE, $4)")
        .bind(&a)
        .bind(&b)
        .bind(&username)
        .bind(auth::now())
        .execute(&state.db)
        .await?;
    state.hub.notify(&target).await;
    Ok(StatusCode::CREATED)
}

async fn ensure_direct_room(db: &PgPool, first: &str, second: &str) -> Result<String, ApiError> {
    let existing = sqlx::query_scalar::<_, String>(
        "SELECT r.id FROM rooms r \
         INNER JOIN room_members a ON a.room_id = r.id AND a.username = $1 \
         INNER JOIN room_members b ON b.room_id = r.id AND b.username = $2 \
         WHERE r.kind = 'direct' LIMIT 1",
    )
    .bind(first)
    .bind(second)
    .fetch_optional(db)
    .await?;
    if let Some(id) = existing { return Ok(id); }

    let room_id = uuid::Uuid::new_v4().to_string();
    let timestamp = auth::now();
    let mut tx = db.begin().await?;
    sqlx::query("INSERT INTO rooms (id, kind, name, created_by, created_at) VALUES ($1, 'direct', NULL, $2, $3)")
        .bind(&room_id)
        .bind(first)
        .bind(timestamp)
        .execute(&mut *tx)
        .await?;
    for member in [first, second] {
        sqlx::query("INSERT INTO room_members (room_id, username, joined_at) VALUES ($1, $2, $3)")
            .bind(&room_id)
            .bind(member)
            .bind(timestamp)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(room_id)
}

pub async fn decide_friend(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<FriendDecisionBody>,
) -> Result<StatusCode, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let other = payload.username.trim().to_ascii_lowercase();
    let (a, b) = pair(&username, &other);
    let requested_by = sqlx::query_scalar::<_, String>(
        "SELECT requested_by FROM friendships WHERE user_a = $1 AND user_b = $2 AND accepted = FALSE",
    )
    .bind(&a)
    .bind(&b)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("Venneanmodningen findes ikke længere."))?;
    if requested_by == username {
        return Err(ApiError::forbidden("Du kan ikke acceptere din egen venneanmodning."));
    }

    if payload.accept {
        sqlx::query("UPDATE friendships SET accepted = TRUE WHERE user_a = $1 AND user_b = $2")
            .bind(&a)
            .bind(&b)
            .execute(&state.db)
            .await?;
        let room_id = ensure_direct_room(&state.db, &username, &other).await?;
        state.hub.notify_many([username, other]).await;
        let _ = room_id;
    } else {
        sqlx::query("DELETE FROM friendships WHERE user_a = $1 AND user_b = $2")
            .bind(&a)
            .bind(&b)
            .execute(&state.db)
            .await?;
        state.hub.notify_many([username, other]).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_group(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateGroupBody>,
) -> Result<StatusCode, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(ApiError::bad_request("Gruppenavnet skal være 1–40 tegn."));
    }
    let members: Vec<String> = payload.members.into_iter()
        .map(|member| member.trim().to_ascii_lowercase())
        .filter(|member| !member.is_empty() && member != &username)
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    if members.is_empty() || members.len() + 1 > MAX_GROUP_MEMBERS {
        return Err(ApiError::bad_request("Vælg mindst én ven. En gruppe kan højst have 20 medlemmer."));
    }
    for member in &members {
        let friends = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM friendships WHERE accepted = TRUE \
             AND ((user_a = $1 AND user_b = $2) OR (user_a = $2 AND user_b = $1)))",
        )
        .bind(&username)
        .bind(member)
        .fetch_one(&state.db)
        .await?;
        if !friends {
            return Err(ApiError::forbidden("Grupper kan kun oprettes med dine accepterede venner."));
        }
    }

    let room_id = uuid::Uuid::new_v4().to_string();
    let timestamp = auth::now();
    let mut tx = state.db.begin().await?;
    sqlx::query("INSERT INTO rooms (id, kind, name, created_by, created_at) VALUES ($1, 'group', $2, $3, $4)")
        .bind(&room_id)
        .bind(name)
        .bind(&username)
        .bind(timestamp)
        .execute(&mut *tx)
        .await?;
    for member in std::iter::once(username.clone()).chain(members.into_iter()) {
        sqlx::query("INSERT INTO room_members (room_id, username, joined_at) VALUES ($1, $2, $3)")
            .bind(&room_id)
            .bind(&member)
            .bind(timestamp)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    notify_room(&state, &room_id).await?;
    Ok(StatusCode::CREATED)
}

pub async fn send_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
    Json(payload): Json<CreateMessageBody>,
) -> Result<Json<Message>, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let content = payload.content.trim();
    if content.is_empty() || content.chars().count() > MAX_MESSAGE_LENGTH {
        return Err(ApiError::bad_request("En besked skal indeholde 1–4.000 tegn."));
    }
    if !room_exists_for_user(&state.db, &room_id, &username).await? {
        return Err(ApiError::not_found("Chatten findes ikke."));
    }
    let created_at = auth::now();
    let message = Message {
        id: uuid::Uuid::new_v4().to_string(),
        author: username,
        content: content.to_owned(),
        created_at,
        expires_at: created_at + MESSAGE_TTL_SECONDS,
        edited_at: None,
        reactions: Vec::new(),
    };
    sqlx::query("INSERT INTO messages (id, room_id, author, content, created_at, expires_at) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(&message.id)
        .bind(&room_id)
        .bind(&message.author)
        .bind(&message.content)
        .bind(message.created_at)
        .bind(message.expires_at)
        .execute(&state.db)
        .await?;
    notify_room(&state, &room_id).await?;
    Ok(Json(message))
}

pub async fn edit_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(message_id): Path<String>,
    Json(payload): Json<EditMessageBody>,
) -> Result<StatusCode, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let content = payload.content.trim();
    if content.is_empty() || content.chars().count() > MAX_MESSAGE_LENGTH {
        return Err(ApiError::bad_request("En besked skal indeholde 1–4.000 tegn."));
    }
    let owner = sqlx::query_as::<_, MessageOwner>("SELECT room_id, author FROM messages WHERE id = $1 AND expires_at > $2")
        .bind(&message_id)
        .bind(auth::now())
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| ApiError::not_found("Beskeden findes ikke længere."))?;
    if owner.author != username {
        return Err(ApiError::forbidden("Du kan kun redigere dine egne beskeder."));
    }
    sqlx::query("UPDATE messages SET content = $1, edited_at = $2 WHERE id = $3")
        .bind(content)
        .bind(auth::now())
        .bind(&message_id)
        .execute(&state.db)
        .await?;
    notify_room(&state, &owner.room_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(message_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    let owner = sqlx::query_as::<_, MessageOwner>("SELECT room_id, author FROM messages WHERE id = $1")
        .bind(&message_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| ApiError::not_found("Beskeden findes ikke længere."))?;
    if owner.author != username {
        return Err(ApiError::forbidden("Du kan kun slette dine egne beskeder."));
    }
    sqlx::query("DELETE FROM messages WHERE id = $1")
        .bind(&message_id)
        .execute(&state.db)
        .await?;
    notify_room(&state, &owner.room_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn toggle_reaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(message_id): Path<String>,
    Json(payload): Json<ToggleReactionBody>,
) -> Result<StatusCode, ApiError> {
    const ALLOWED: [&str; 8] = ["👍", "❤️", "😂", "😮", "😢", "🔥", "👏", "💡"];
    let username = auth::authenticate(&state, &headers).await?;
    if !ALLOWED.contains(&payload.emoji.as_str()) {
        return Err(ApiError::bad_request("Den reaktion understøttes ikke."));
    }
    let owner = sqlx::query_as::<_, MessageOwner>("SELECT room_id, author FROM messages WHERE id = $1 AND expires_at > $2")
        .bind(&message_id)
        .bind(auth::now())
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| ApiError::not_found("Beskeden findes ikke længere."))?;
    if !room_exists_for_user(&state.db, &owner.room_id, &username).await? {
        return Err(ApiError::not_found("Beskeden findes ikke længere."));
    }
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM reactions WHERE message_id = $1 AND username = $2 AND emoji = $3)",
    )
    .bind(&message_id)
    .bind(&username)
    .bind(&payload.emoji)
    .fetch_one(&state.db)
    .await?;
    if exists {
        sqlx::query("DELETE FROM reactions WHERE message_id = $1 AND username = $2 AND emoji = $3")
            .bind(&message_id)
            .bind(&username)
            .bind(&payload.emoji)
            .execute(&state.db)
            .await?;
    } else {
        sqlx::query("INSERT INTO reactions (message_id, username, emoji, created_at) VALUES ($1, $2, $3, $4)")
            .bind(&message_id)
            .bind(&username)
            .bind(&payload.emoji)
            .bind(auth::now())
            .execute(&state.db)
            .await?;
    }
    notify_room(&state, &owner.room_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
