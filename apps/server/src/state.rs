use std::collections::HashSet;
use sqlx::PgPool;
use crate::hub::Hub;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub hub: Hub,
    pub invite_code: String,
    pub admins: HashSet<String>,
}
