use std::{process::Command, sync::mpsc::{self, Receiver, Sender}, time::{Duration, Instant}};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, Vec2};
use futures_util::{SinkExt, StreamExt};
use reqwest::Method;
use serde_json::json;
use super_debate_protocol::{
    AuthResponse, Bootstrap, CreateGroupBody, CreateMessageBody, FriendDecisionBody,
    FriendRequestBody, Message, Room, RoomKind, ServerEvent,
};
use crate::{api, storage::{self, Settings}, theme::{self, Palette}, update::{self, UpdateInfo}, widgets};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Chats, Friends, Settings }

enum UiEvent {
    Auth(Result<AuthResponse, String>),
    Bootstrap(Result<Bootstrap, String>),
    Action(Result<(), String>),
    MessageSent { content: String, result: Result<Message, String> },
    Refresh,
    Live(bool),
    UpdateCheck(Result<Option<UpdateInfo>, String>),
    UpdateDownload(Result<(), String>),
}

pub struct SuperDebateApp {
    client: reqwest::Client,
    runtime: tokio::runtime::Runtime,
    sender: Sender<UiEvent>,
    receiver: Receiver<UiEvent>,
    live_task: Option<tokio::task::JoinHandle<()>>,
    settings: Settings,
    username_input: String,
    password_input: String,
    invite_code: String,
    register_mode: bool,
    token: Option<String>,
    bootstrap: Option<Bootstrap>,
    selected_room: Option<String>,
    page: Page,
    search: String,
    draft: String,
    friend_input: String,
    group_name: String,
    group_members: Vec<String>,
    editing_message: Option<String>,
    edit_draft: String,
    confirm_delete: Option<String>,
    auth_error: Option<String>,
    toast: Option<(String, Instant)>,
    busy: bool,
    live: bool,
    dark_mode: bool,
    last_refresh: Instant,
    update_info: Option<UpdateInfo>,
    update_checking: bool,
    update_downloading: bool,
    update_error: Option<String>,
    release_notes: Option<(String, String)>,
    logo: egui::TextureHandle,
    sidebar_visible: bool,
    server_settings_open: bool,
    server_url_input: String,
    server_settings_error: Option<String>,
}

impl SuperDebateApp {
    pub fn new(ctx: &eframe::CreationContext<'_>) -> Self {
        let settings = storage::load_settings();
        let client = api::client().expect("HTTP client can be created");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("super-debate-async")
            .build()
            .expect("Tokio runtime can be created");
        let (sender, receiver) = mpsc::channel();
        theme::apply(&ctx.egui_ctx, settings.dark_mode);
        egui_extras::install_image_loaders(&ctx.egui_ctx);
        let logo_image = image::load_from_memory(include_bytes!("../../../assets/super-debate.png"))
            .expect("embedded Super Debate logo is valid")
            .to_rgba8();
        let (logo_width, logo_height) = logo_image.dimensions();
        let logo_pixels = logo_image.as_raw();
        let logo = ctx.egui_ctx.load_texture(
            "super-debate-logo",
            egui::ColorImage::from_rgba_unmultiplied([logo_width as usize, logo_height as usize], logo_pixels),
            egui::TextureOptions::LINEAR,
        );
        let release_notes = storage::take_pending_update();

        let mut app = Self {
            client,
            runtime,
            sender,
            receiver,
            live_task: None,
            username_input: settings.username.clone(),
            password_input: String::new(),
            invite_code: String::new(),
            register_mode: false,
            token: None,
            bootstrap: None,
            selected_room: None,
            page: Page::Chats,
            search: String::new(),
            draft: String::new(),
            friend_input: String::new(),
            group_name: String::new(),
            group_members: Vec::new(),
            editing_message: None,
            edit_draft: String::new(),
            confirm_delete: None,
            auth_error: None,
            toast: None,
            busy: false,
            live: false,
            dark_mode: settings.dark_mode,
            last_refresh: Instant::now(),
            update_info: None,
            update_checking: false,
            update_downloading: false,
            update_error: None,
            release_notes,
            logo,
            sidebar_visible: true,
            server_settings_open: false,
            server_url_input: settings.server_url.clone(),
            server_settings_error: None,
            settings,
        };

        if let Some(token) = storage::load_token(&app.username_input) {
            app.token = Some(token);
            app.spawn_refresh();
            app.start_live_updates();
        }
        app.check_for_updates();
        app
    }

    fn palette(&self) -> Palette { theme::palette(self.dark_mode) }

    fn set_toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
    }

    fn start_call(&mut self) {
        if self.selected_room.is_none() {
            self.set_toast(tr(&self.settings.language, "Vælg først en chat.", "Select a chat first."));
            return;
        }
        let call_id = uuid::Uuid::new_v4().simple().to_string();
        let url = format!("https://meet.jit.si/SuperDebate-{call_id}");
        self.draft = format!("{}\n{url}", tr(&self.settings.language, "Kom med i mit Super Debate-opkald:", "Join my Super Debate call:"));
        self.send_message();
        match open_external_url(&url) {
            Ok(()) => self.set_toast(tr(&self.settings.language, "Opkaldet åbnes i din browser. Invitationen sendes i chatten.", "The call is opening in your browser. The invite is being sent in chat.")),
            Err(error) => self.set_toast(format!("{} {error}", tr(&self.settings.language, "Kunne ikke åbne opkaldet:", "Could not open the call:"))),
        }
    }

    fn join_call(&mut self, url: &str) {
        match open_external_url(url) {
            Ok(()) => self.set_toast(tr(&self.settings.language, "Åbner opkaldet i din browser.", "Opening the call in your browser.")),
            Err(error) => self.set_toast(format!("{} {error}", tr(&self.settings.language, "Kunne ikke åbne opkaldet:", "Could not open the call:"))),
        }
    }

    fn spawn_auth(&mut self, signup: bool) {
        let base = self.settings.server_url.trim().trim_end_matches('/').to_owned();
        if !(base.starts_with("https://") || base.starts_with("http://")) {
            self.auth_error = Some(tr(&self.settings.language, "Serveradressen skal begynde med https://", "The server address must start with https://").to_owned());
            return;
        }
        let username = self.username_input.trim().to_owned();
        let password = self.password_input.clone();
        let invite = self.invite_code.clone();
        let client = self.client.clone();
        let sender = self.sender.clone();
        self.busy = true;
        self.auth_error = None;
        self.runtime.spawn(async move {
            let (endpoint, body) = if signup {
                ("/api/auth/signup", json!({"username": username, "password": password, "invite_code": invite}))
            } else {
                ("/api/auth/login", json!({"username": username, "password": password}))
            };
            let result = api::request::<AuthResponse>(&client, Method::POST, &base, endpoint, None, Some(body)).await;
            let _ = sender.send(UiEvent::Auth(result));
        });
    }

    fn after_auth(&mut self, session: AuthResponse) {
        self.busy = false;
        self.username_input = session.username.clone();
        self.settings.username = session.username.clone();
        if let Err(error) = storage::save_token(&session.username, &session.token) {
            self.set_toast(format!("{} {error}", tr(&self.settings.language, "Logget ind, men Windows kunne ikke gemme auto-login:", "Signed in, but Windows could not save auto sign-in:")));
        }
        let _ = storage::save_settings(&self.settings);
        self.token = Some(session.token);
        self.password_input.clear();
        self.invite_code.clear();
        self.page = Page::Chats;
        self.start_live_updates();
        self.spawn_refresh();
    }

    fn spawn_refresh(&mut self) {
        let (Some(token), base) = (self.token.clone(), self.settings.server_url.trim().trim_end_matches('/').to_owned()) else { return; };
        let client = self.client.clone();
        let sender = self.sender.clone();
        self.last_refresh = Instant::now();
        self.runtime.spawn(async move {
            let result = api::request::<Bootstrap>(&client, Method::GET, &base, "/api/bootstrap", Some(&token), None).await;
            let _ = sender.send(UiEvent::Bootstrap(result));
        });
    }

    fn spawn_action(&self, method: Method, endpoint: String, body: Option<serde_json::Value>) {
        let Some(token) = self.token.clone() else { return; };
        let base = self.settings.server_url.trim().trim_end_matches('/').to_owned();
        let client = self.client.clone();
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = api::request::<serde_json::Value>(&client, method, &base, &endpoint, Some(&token), body)
                .await.map(|_| ());
            let _ = sender.send(UiEvent::Action(result));
        });
    }

    fn send_message(&mut self) {
        let content = self.draft.trim().to_owned();
        let Some(room_id) = self.selected_room.clone() else { return; };
        if content.is_empty() { return; }
        if content.chars().count() > super_debate_protocol::MAX_MESSAGE_LENGTH {
            self.set_toast(tr(&self.settings.language, "Beskeden må højst være 4.000 tegn.", "Messages can contain up to 4,000 characters."));
            return;
        }
        let Some(token) = self.token.clone() else { return; };
        let base = self.settings.server_url.trim().trim_end_matches('/').to_owned();
        let client = self.client.clone();
        let sender = self.sender.clone();
        let request = CreateMessageBody { content: content.clone() };
        let body = api::json_body(&request).ok();
        self.runtime.spawn(async move {
            let result = api::request::<Message>(&client, Method::POST, &base, &format!("/api/rooms/{room_id}/messages"), Some(&token), body).await;
            let _ = sender.send(UiEvent::MessageSent { content, result });
        });
    }

    fn start_live_updates(&mut self) {
        if let Some(task) = self.live_task.take() { task.abort(); }
        let (Some(token), base) = (self.token.clone(), self.settings.server_url.trim().trim_end_matches('/').to_owned()) else { return; };
        let sender = self.sender.clone();
        self.live_task = Some(self.runtime.spawn(async move {
            use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::{header::AUTHORIZATION, HeaderValue}};
            let websocket_base = base.replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
            let url = format!("{websocket_base}/api/events");
            let Ok(mut request) = url.into_client_request() else {
                let _ = sender.send(UiEvent::Live(false));
                return;
            };
            let Ok(auth_header) = HeaderValue::from_str(&format!("Bearer {token}")) else {
                let _ = sender.send(UiEvent::Live(false));
                return;
            };
            request.headers_mut().insert(AUTHORIZATION, auth_header);
            loop {
                match tokio_tungstenite::connect_async(request.clone()).await {
                    Ok((socket, _)) => {
                        let _ = sender.send(UiEvent::Live(true));
                        let (mut outgoing, mut incoming) = socket.split();
                        let mut heartbeat = tokio::time::interval(Duration::from_secs(30));
                        loop {
                            tokio::select! {
                                _ = heartbeat.tick() => {
                                    use tokio_tungstenite::tungstenite::Message;
                                    if outgoing.send(Message::Ping(Vec::new().into())).await.is_err() { break; }
                                }
                                message = incoming.next() => {
                                    use tokio_tungstenite::tungstenite::Message;
                                    match message {
                                        Some(Ok(Message::Text(text))) => {
                                            if let Ok(ServerEvent::Refresh) = serde_json::from_str::<ServerEvent>(text.as_ref()) {
                                                let _ = sender.send(UiEvent::Refresh);
                                            }
                                        }
                                        Some(Ok(Message::Close(_))) | None => break,
                                        Some(Err(_)) => break,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => {}
                }
                let _ = sender.send(UiEvent::Live(false));
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }));
    }

    fn check_for_updates(&mut self) {
        self.update_checking = true;
        self.update_error = None;
        let client = self.client.clone();
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = update::check(&client).await;
            let _ = sender.send(UiEvent::UpdateCheck(result));
        });
    }

    fn install_update(&mut self) {
        let Some(info) = self.update_info.clone() else { return; };
        self.update_downloading = true;
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = update::download_and_install(&info).await.map(|_| ());
            let _ = sender.send(UiEvent::UpdateDownload(result));
        });
    }

    fn logout(&mut self) {
        if let Some(task) = self.live_task.take() { task.abort(); }
        if let Some(token) = self.token.clone() {
            let base = self.settings.server_url.clone();
            let client = self.client.clone();
            self.runtime.spawn(async move {
                let _: Result<serde_json::Value, String> = api::request(&client, Method::POST, &base, "/api/auth/logout", Some(&token), None).await;
            });
        }
        storage::delete_token(&self.settings.username);
        self.token = None;
        self.bootstrap = None;
        self.selected_room = None;
        self.draft.clear();
        self.live = false;
        self.set_toast(tr(&self.settings.language, "Du er logget ud.", "You have signed out."));
    }

    fn current_room(&self) -> Option<&Room> {
        let selected = self.selected_room.as_ref()?;
        self.bootstrap.as_ref()?.rooms.iter().find(|room| &room.id == selected)
    }

    fn room_title(&self, room: &Room) -> String {
        match room.kind {
            RoomKind::Group => room.name.clone().unwrap_or_else(|| "Gruppe".to_owned()),
            RoomKind::Direct => room.members.iter().find(|member| *member != &self.settings.username).cloned().unwrap_or_else(|| "Chat".to_owned()),
        }
    }

    fn choose_friend_chat(&mut self, friend: &str) {
        if let Some(room) = self.bootstrap.as_ref().and_then(|state| state.rooms.iter().find(|room| {
            room.kind == RoomKind::Direct && room.members.iter().any(|member| member == friend)
        })) {
            self.selected_room = Some(room.id.clone());
            self.page = Page::Chats;
        } else {
            self.set_toast(tr(&self.settings.language, "Chatten bliver oprettet, når venneanmodningen er accepteret.", "The chat will be created after the friend request is accepted."));
        }
    }

    fn handle_events(&mut self) {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                UiEvent::Auth(result) => {
                    self.busy = false;
                    match result {
                        Ok(session) => self.after_auth(session),
                        Err(error) => self.auth_error = Some(error),
                    }
                }
                UiEvent::Bootstrap(result) => {
                    self.busy = false;
                    match result {
                        Ok(state) => {
                            if self.selected_room.as_ref().is_none_or(|id| !state.rooms.iter().any(|room| &room.id == id)) {
                                self.selected_room = state.rooms.first().map(|room| room.id.clone());
                            }
                            self.bootstrap = Some(state);
                            self.last_refresh = Instant::now();
                        }
                        Err(error) => {
                            if error.contains("logge ind") {
                                self.logout();
                                self.auth_error = Some("Din session er udløbet. Log ind igen.".to_owned());
                            } else {
                                self.set_toast(error);
                            }
                        }
                    }
                }
                UiEvent::Action(result) => match result {
                    Ok(()) => self.spawn_refresh(),
                    Err(error) => self.set_toast(error),
                },
                UiEvent::MessageSent { content, result } => match result {
                    Ok(_) => {
                        if self.draft.trim() == content { self.draft.clear(); }
                        self.spawn_refresh();
                    }
                    Err(error) => self.set_toast(error),
                },
                UiEvent::Refresh => self.spawn_refresh(),
                UiEvent::Live(connected) => self.live = connected,
                UiEvent::UpdateCheck(result) => {
                    self.update_checking = false;
                    match result {
                        Ok(update) => self.update_info = update,
                        Err(error) => self.update_error = Some(error),
                    }
                }
                UiEvent::UpdateDownload(result) => {
                    self.update_downloading = false;
                    match result {
                        Ok(()) => std::process::exit(0),
                        Err(error) => {
                            storage::clear_pending_update();
                            self.update_error = Some(error);
                        }
                    }
                }
            }
        }
    }


    fn open_server_settings(&mut self) {
        self.server_url_input = self.settings.server_url.clone();
        self.server_settings_error = None;
        self.server_settings_open = true;
    }

    fn save_server_address(&mut self) {
        let address = self.server_url_input.trim().trim_end_matches('/').to_owned();
        if !(address.starts_with("https://") || address.starts_with("http://")) {
            self.server_settings_error = Some(tr(
                &self.settings.language,
                "Adressen skal begynde med https:// eller http://.",
                "The address must start with https:// or http://.",
            ).to_owned());
            return;
        }
        if address.chars().any(char::is_whitespace) {
            self.server_settings_error = Some(tr(
                &self.settings.language,
                "Serveradressen må ikke indeholde mellemrum.",
                "The server address cannot contain spaces.",
            ).to_owned());
            return;
        }

        self.settings.server_url = address.clone();
        match storage::save_settings(&self.settings) {
            Ok(()) => {
                self.server_url_input = address;
                self.server_settings_error = None;
                self.server_settings_open = false;
                self.set_toast(tr(
                    &self.settings.language,
                    "Serveradressen er gemt.",
                    "Server address saved.",
                ));
                if self.token.is_some() {
                    self.start_live_updates();
                    self.spawn_refresh();
                }
            }
            Err(error) => self.server_settings_error = Some(error),
        }
    }

    fn draw_server_settings_button(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        egui::Area::new(egui::Id::new("server-settings-button"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-20.0, 18.0))
            .show(ctx, |ui| {
                let icon = egui::Image::new(egui::include_image!("../../../assets/icons/settings.svg"))
                    .fit_to_exact_size(Vec2::splat(19.0))
                    .tint(p.secondary);
                let response = ui.add(
                    egui::Button::image(icon)
                        .min_size(Vec2::splat(42.0))
                        .corner_radius(CornerRadius::same(14)),
                );
                if response.on_hover_text(tr(
                    &self.settings.language,
                    "Server og indstillinger",
                    "Server and settings",
                )).clicked() {
                    self.open_server_settings();
                }
            });
    }

    fn draw_auth(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        egui::CentralPanel::default().frame(Frame::new().fill(p.background).inner_margin(Margin::same(24))).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.12).max(28.0));
                ui.image((self.logo.id(), Vec2::new(78.0, 78.0)));
                ui.add_space(6.0);
                ui.label(RichText::new("Super Debate").size(31.0).strong().color(p.text));
                ui.label(RichText::new(tr(&self.settings.language, "Samtaler med plads til holdninger.", "Conversations for every point of view.")).size(14.0).color(p.secondary));
                ui.add_space(24.0);
                let card_width = 390.0_f32.min(ui.available_width() - 24.0);
                egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(24)).inner_margin(Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_width(card_width);
                        ui.label(RichText::new(if self.register_mode { tr(&self.settings.language, "Opret din konto", "Create your account") } else { tr(&self.settings.language, "Velkommen tilbage", "Welcome back") }).size(21.0).strong());
                        ui.label(RichText::new(tr(&self.settings.language, "Brug din Super Debate-konto til at fortsætte.", "Sign in to continue to Super Debate.")).size(13.0).color(p.secondary));
                        ui.add_space(14.0);
                        ui.label(RichText::new(tr(&self.settings.language, "Brugernavn", "Username")).size(12.0).strong().color(p.secondary));
                        ui.add(TextEdit::singleline(&mut self.username_input).hint_text(tr(&self.settings.language, "Dit brugernavn", "Your username")).desired_width(f32::INFINITY));
                        ui.add_space(8.0);
                        ui.label(RichText::new(tr(&self.settings.language, "Adgangskode", "Password")).size(12.0).strong().color(p.secondary));
                        ui.add(TextEdit::singleline(&mut self.password_input).password(true).hint_text(tr(&self.settings.language, "Mindst 8 tegn", "At least 8 characters")).desired_width(f32::INFINITY));
                        if self.register_mode {
                            ui.add_space(8.0);
                            ui.label(RichText::new(tr(&self.settings.language, "Invitationskode", "Invite code")).size(12.0).strong().color(p.secondary));
                            ui.add(TextEdit::singleline(&mut self.invite_code).password(true).hint_text(tr(&self.settings.language, "Kode fra administratoren", "Code from an administrator")).desired_width(f32::INFINITY));
                        }
                        if let Some(error) = &self.auth_error {
                            ui.add_space(8.0);
                            ui.label(RichText::new(error).size(12.0).color(p.danger));
                        }
                        ui.add_space(16.0);
                        let label = if self.busy { tr(&self.settings.language, "Forbinder…", "Connecting…") } else if self.register_mode { tr(&self.settings.language, "Opret konto", "Create account") } else { tr(&self.settings.language, "Log ind", "Sign in") };
                        let response = ui.add_enabled(!self.busy, egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
                            .fill(p.accent).corner_radius(CornerRadius::same(14)).min_size(Vec2::new(card_width, 44.0)));
                        if response.clicked() { self.spawn_auth(self.register_mode); }
                        ui.add_space(10.0);
                        ui.horizontal_centered(|ui| {
                            ui.label(RichText::new(if self.register_mode { tr(&self.settings.language, "Har du allerede en konto?", "Already have an account?") } else { tr(&self.settings.language, "Ny på Super Debate?", "New to Super Debate?") }).size(12.0).color(p.secondary));
                            if ui.link(if self.register_mode { tr(&self.settings.language, "Log ind", "Sign in") } else { tr(&self.settings.language, "Opret konto", "Create account") }).clicked() {
                                self.register_mode = !self.register_mode;
                                self.auth_error = None;
                            }
                        });
                    });
                ui.add_space(20.0);
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(tr(&self.settings.language, "Sprog", "Language")).size(11.0).color(p.muted));
                    let mut language_changed = false;
                    egui::ComboBox::from_id_salt("login-language")
                        .selected_text(if self.settings.language == "en" { "English" } else { "Dansk" })
                        .show_ui(ui, |ui| {
                            language_changed |= ui.selectable_value(&mut self.settings.language, "da".to_owned(), "Dansk").changed();
                            language_changed |= ui.selectable_value(&mut self.settings.language, "en".to_owned(), "English").changed();
                        });
                    if language_changed { let _ = storage::save_settings(&self.settings); }
                });
                ui.label(RichText::new(format!("Server: {}", self.settings.server_url)).size(11.0).color(p.muted));
                ui.label(RichText::new(format!("{} {} · {}", tr(&self.settings.language, "Version", "Version"), env!("CARGO_PKG_VERSION"), tr(&self.settings.language, "Gratis og open source", "Free and open source"))).size(11.0).color(p.muted));
            });
        });
    }

    fn draw_shell(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        if self.sidebar_visible {
            egui::SidePanel::left("super-debate-sidebar")
                .default_width(284.0).width_range(235.0..=360.0).resizable(true)
                .frame(Frame::new().fill(p.sidebar).inner_margin(Margin::same(16)))
                .show(ctx, |ui| self.draw_sidebar(ui, p));
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.background).inner_margin(Margin::same(14)))
            .show(ctx, |ui| match self.page {
                Page::Chats => self.draw_chat(ui, p),
                Page::Friends => self.draw_friends(ui, p),
                Page::Settings => self.draw_settings(ui, p),
            });
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, p: Palette) {
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), Vec2::new(38.0, 38.0)));
            ui.vertical(|ui| {
                ui.label(RichText::new("Super Debate").size(18.0).strong());
                ui.label(RichText::new("CHAT · CONNECT · DEBATE").size(10.0).color(p.muted).strong());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new("‹").small().corner_radius(CornerRadius::same(10))).on_hover_text(tr(&self.settings.language, "Skjul sidepanelet", "Hide sidebar")).clicked() {
                    self.sidebar_visible = false;
                }
            });
        });
        ui.add_space(20.0);

        let nav_width = ui.available_width();
        for (page, label, icon) in [
            (
                Page::Chats,
                tr(&self.settings.language, "Chats", "Chats"),
                egui::Image::new(egui::include_image!("../../../assets/icons/messages-square.svg")),
            ),
            (
                Page::Friends,
                tr(&self.settings.language, "Kontakter", "Contacts"),
                egui::Image::new(egui::include_image!("../../../assets/icons/users-round.svg")),
            ),
            (
                Page::Settings,
                tr(&self.settings.language, "Indstillinger", "Settings"),
                egui::Image::new(egui::include_image!("../../../assets/icons/settings.svg")),
            ),
        ] {
            let active = self.page == page;
            let fill = if active { p.surface_hover } else { p.sidebar };
            let text = if active { p.accent } else { p.secondary };
            if widgets::squircle_with_icon(ui, icon, label, nav_width, 42.0, fill, text, active).clicked() {
                self.page = page;
            }
            ui.add_space(3.0);
        }

        ui.add_space(16.0);
        match self.page {
            Page::Chats => {
                ui.label(RichText::new(tr(&self.settings.language, "DINE SAMTALER", "YOUR CHATS")).size(10.0).strong().color(p.muted));
                ui.add_space(6.0);
                ui.add(TextEdit::singleline(&mut self.search).hint_text(tr(&self.settings.language, "Søg i chats…", "Search chats…")).desired_width(f32::INFINITY));
                ui.add_space(8.0);
                let username = self.settings.username.clone();
                let filter = self.search.to_lowercase();
                let rooms: Vec<Room> = self.bootstrap.as_ref().map(|state| state.rooms.iter().filter(|room| {
                    let title = match room.kind {
                        RoomKind::Group => room.name.clone().unwrap_or_default(),
                        RoomKind::Direct => room.members.iter().find(|member| *member != &username).cloned().unwrap_or_default(),
                    };
                    filter.is_empty() || title.to_lowercase().contains(&filter)
                }).cloned().collect()).unwrap_or_default();
                let no_rooms = rooms.is_empty();
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for room in &rooms {
                        let title = self.room_title(&room);
                        let preview = room.messages.last().map(|message| message.content.as_str()).unwrap_or(tr(&self.settings.language, "Start samtalen", "Start the conversation"));
                        let label = format!("{}   {}\n{}", if room.kind == RoomKind::Group { "◉" } else { "●" }, title, preview.chars().take(36).collect::<String>());
                        let selected = self.selected_room.as_ref() == Some(&room.id);
                        let fill = if selected { p.surface_hover } else { p.sidebar };
                        let color = if selected { p.text } else { p.secondary };
                        let response = widgets::squircle(ui, &label, ui.available_width(), 58.0, fill, color, selected);
                        if response.clicked() {
                            self.selected_room = Some(room.id.clone());
                            self.page = Page::Chats;
                        }
                        ui.add_space(3.0);
                    }
                    if no_rooms {
                        ui.add_space(18.0);
                        ui.label(RichText::new(tr(&self.settings.language, "Ingen chats endnu", "No chats yet")).color(p.muted).size(13.0));
                        ui.label(RichText::new(tr(&self.settings.language, "Tilføj en kontakt for at starte.", "Add a contact to get started.")).color(p.muted).size(11.0));
                    }
                });
            }
            Page::Friends => {
                let (incoming, outgoing, friends) = self.bootstrap.as_ref().map(|s| (s.incoming_requests.len(), s.outgoing_requests.len(), s.friends.len())).unwrap_or_default();
                ui.label(RichText::new(format!("{friends} {}", tr(&self.settings.language, "venner", "friends"))).color(p.secondary).size(13.0));
                ui.label(RichText::new(format!("{incoming} {} · {outgoing} {}", tr(&self.settings.language, "indgående", "incoming"), tr(&self.settings.language, "udgående anmodninger", "outgoing requests"))).color(p.muted).size(11.0));
                ui.add_space(8.0);
                if ui.button(tr(&self.settings.language, "＋  Tilføj kontakt", "＋  Add contact")).clicked() { self.friend_input.clear(); }
            }
            Page::Settings => {
                ui.label(RichText::new(tr(&self.settings.language, "Din konto", "Your account")).size(13.0).strong());
                ui.label(RichText::new(&self.settings.username).color(p.secondary));
                ui.add_space(8.0);
                if ui.button(tr(&self.settings.language, "Log ud", "Sign out")).clicked() { self.logout(); }
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let status_color = if self.live { p.success } else { p.muted };
                ui.label(RichText::new("●").color(status_color).size(11.0));
                ui.vertical(|ui| {
                    ui.label(RichText::new(&self.settings.username).strong().size(13.0));
                    let admin = self.bootstrap.as_ref().is_some_and(|state| state.is_admin);
                    if admin { ui.label(RichText::new("ADMIN").size(9.0).strong().color(p.accent)); }
                    ui.label(RichText::new(if self.live { tr(&self.settings.language, "Forbundet", "Connected") } else { tr(&self.settings.language, "Forbinder…", "Connecting…") }).size(10.0).color(p.muted));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(egui::Button::new("⚙").small()).on_hover_text(tr(&self.settings.language, "Indstillinger", "Settings")).clicked() { self.page = Page::Settings; }
                });
            });
        });
    }

    fn draw_chat(&mut self, ui: &mut egui::Ui, p: Palette) {
        if !self.sidebar_visible {
            ui.horizontal(|ui| {
                if ui.button(tr(&self.settings.language, "☰  Vis samtaler", "☰  Show chats")).clicked() { self.sidebar_visible = true; }
                ui.separator();
                ui.label(RichText::new("Super Debate").strong());
            });
        }
        let Some(room) = self.current_room().cloned() else {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.27).max(60.0));
                ui.image((self.logo.id(), Vec2::new(88.0, 88.0)));
                ui.label(RichText::new(tr(&self.settings.language, "Velkommen til Super Debate", "Welcome to Super Debate")).size(24.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Vælg en samtale, eller tilføj en kontakt for at komme i gang.", "Choose a chat or add a contact to get started.")).size(13.0).color(p.secondary));
                if ui.button(tr(&self.settings.language, "Åbn kontakter", "Open contacts")).clicked() { self.page = Page::Friends; }
            });
            return;
        };
        let title = self.room_title(&room);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).size(18.0).strong());
                        let members = if room.kind == RoomKind::Group { format!("{} {}", room.members.len(), tr(&self.settings.language, "medlemmer", "members")) } else { tr(&self.settings.language, "Privat samtale", "Direct message").to_owned() };
                        ui.label(RichText::new(members).size(11.0).color(p.muted));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr(&self.settings.language, "☎  Start opkald", "☎  Start call")).clicked() { self.start_call(); }
                        ui.label(RichText::new(tr(&self.settings.language, "⌛ Beskeder slettes efter 24 timer", "⌛ Messages expire after 24 hours")).size(11.0).color(p.muted));
                    });
                });
            });
        ui.add_space(8.0);

        let now = chrono::Utc::now().timestamp();
        ScrollArea::vertical().id_salt(format!("messages-{}", room.id)).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
            if room.messages.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(100.0);
                    ui.label(RichText::new("✧").size(38.0).color(p.accent));
                    ui.label(RichText::new(tr(&self.settings.language, "Her starter samtalen", "Your conversation starts here")).size(19.0).strong());
                    ui.label(RichText::new(tr(&self.settings.language, "Skriv den første besked nedenfor.", "Write the first message below.")).size(12.0).color(p.muted));
                });
            }
            for message in &room.messages {
                let own = message.author == self.settings.username;
                egui::Frame::new()
                    .fill(if own { p.surface_hover } else { p.received })
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(17))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(760.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&message.author).strong().size(12.0).color(if own { p.accent } else { p.text }));
                            ui.label(RichText::new(format_time(message.created_at)).size(10.0).color(p.muted));
                            if message.edited_at.is_some() { ui.label(RichText::new(tr(&self.settings.language, "redigeret", "edited")).size(10.0).italics().color(p.muted)); }
                            let remaining = (message.expires_at - now).max(0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(if self.settings.language == "en" { format!("{}h {}m", remaining / 3600, (remaining % 3600) / 60) } else { format!("{}t {}m", remaining / 3600, (remaining % 3600) / 60) }).size(10.0).color(p.muted));
                            });
                        });
                        if self.editing_message.as_deref() == Some(&message.id) {
                            ui.add(TextEdit::multiline(&mut self.edit_draft).desired_rows(2).desired_width(f32::INFINITY));
                            ui.horizontal(|ui| {
                                if ui.button(tr(&self.settings.language, "Gem ændring", "Save changes")).clicked() {
                                    let body = json!({"content": self.edit_draft.trim()});
                                    self.spawn_action(Method::PATCH, format!("/api/messages/{}", message.id), Some(body));
                                    self.editing_message = None;
                                }
                                if ui.button(tr(&self.settings.language, "Annullér", "Cancel")).clicked() { self.editing_message = None; }
                            });
                        } else {
                            ui.label(RichText::new(&message.content).size(14.0).color(p.text));
                            if let Some(url) = message.content.split_whitespace().find(|part| part.starts_with("https://meet.jit.si/")) {
                                if ui.button(tr(&self.settings.language, "Deltag i opkald", "Join call")).clicked() {
                                    self.join_call(url);
                                }
                            }
                        }
                        if !message.reactions.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for reaction in &message.reactions {
                                    let selected = reaction.users.iter().any(|user| user == &self.settings.username);
                                    let label = format!("{} {}", reaction.emoji, reaction.users.len());
                                    let response = ui.add(egui::Button::new(label).small().fill(if selected { p.surface_hover } else { p.surface }).corner_radius(CornerRadius::same(10)));
                                    if response.clicked() {
                                        self.spawn_action(Method::POST, format!("/api/messages/{}/reactions", message.id), Some(json!({"emoji": reaction.emoji})));
                                    }
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            for emoji in ["👍", "❤️", "😂", "🔥"] {
                                if ui.add(egui::Button::new(emoji).small().fill(p.surface).corner_radius(CornerRadius::same(9))).clicked() {
                                    self.spawn_action(Method::POST, format!("/api/messages/{}/reactions", message.id), Some(json!({"emoji": emoji})));
                                }
                            }
                            if own {
                                if ui.small_button(tr(&self.settings.language, "Redigér", "Edit")).clicked() {
                                    self.editing_message = Some(message.id.clone());
                                    self.edit_draft = message.content.clone();
                                }
                                if ui.small_button(tr(&self.settings.language, "Slet", "Delete")).clicked() { self.confirm_delete = Some(message.id.clone()); }
                            }
                        });
                    });
                ui.add_space(6.0);
            }
        });

        ui.add_space(8.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(18)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 95.0).max(120.0);
                    let response = ui.add_sized([width, 40.0], TextEdit::singleline(&mut self.draft)
                        .hint_text(tr(&self.settings.language, "Skriv en besked…  (Ctrl + Enter for at sende)", "Write a message…  (Ctrl + Enter to send)")));
                    let enter = response.has_focus() && ui.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::Enter));
                    let send = ui.add_enabled(!self.draft.trim().is_empty(), egui::Button::new(RichText::new(tr(&self.settings.language, "Send  ↑", "Send  ↑")).strong().color(Color32::WHITE))
                        .fill(p.accent).corner_radius(CornerRadius::same(13)).min_size(Vec2::new(78.0, 40.0)));
                    if send.clicked() || enter { self.send_message(); }
                });
            });
    }

    fn draw_friends(&mut self, ui: &mut egui::Ui, p: Palette) {
        widgets::section_title(ui, tr(&self.settings.language, "Kontakter", "Contacts"), tr(&self.settings.language, "Find venner, accepter anmodninger, og saml folk i en gruppe.", "Find friends, accept requests, and create a group."));
        ui.add_space(18.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Tilføj en kontakt", "Add a contact")).size(15.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Skriv personens præcise brugernavn.", "Enter the person’s exact username.")).size(12.0).color(p.secondary));
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.friend_input).hint_text(tr(&self.settings.language, "Brugernavn", "Username")).desired_width(280.0));
                    if ui.button(tr(&self.settings.language, "Send anmodning", "Send request")).clicked() && !self.friend_input.trim().is_empty() {
                        let body = FriendRequestBody { username: self.friend_input.trim().to_owned() };
                        self.spawn_action(Method::POST, "/api/friends/request".to_owned(), api::json_body(&body).ok());
                        self.friend_input.clear();
                    }
                });
            });
        ui.add_space(14.0);

        let state = self.bootstrap.clone().unwrap_or(Bootstrap {
            username: self.settings.username.clone(), created_at: 0, is_admin: false, friends: vec![], incoming_requests: vec![], outgoing_requests: vec![], rooms: vec![],
        });

        if !state.incoming_requests.is_empty() {
            ui.label(RichText::new(tr(&self.settings.language, "VENTENDE ANMODNINGER", "PENDING REQUESTS")).size(10.0).strong().color(p.muted));
            ui.add_space(6.0);
            for username in &state.incoming_requests {
                egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("♙  {username}")).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(tr(&self.settings.language, "Acceptér", "Accept")).clicked() {
                                    let body = FriendDecisionBody { username: username.clone(), accept: true };
                                    self.spawn_action(Method::POST, "/api/friends/respond".to_owned(), api::json_body(&body).ok());
                                }
                                if ui.small_button(tr(&self.settings.language, "Afvis", "Decline")).clicked() {
                                    let body = FriendDecisionBody { username: username.clone(), accept: false };
                                    self.spawn_action(Method::POST, "/api/friends/respond".to_owned(), api::json_body(&body).ok());
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
        }

        if !state.outgoing_requests.is_empty() {
            ui.label(RichText::new(tr(&self.settings.language, "AFVENTER SVAR", "AWAITING RESPONSE")).size(10.0).strong().color(p.muted));
            ui.horizontal_wrapped(|ui| {
                for username in &state.outgoing_requests {
                    ui.label(RichText::new(format!("◷  {username}")).size(12.0).color(p.secondary));
                }
            });
            ui.add_space(10.0);
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(&self.settings.language, "DINE VENNER", "YOUR FRIENDS")).size(10.0).strong().color(p.muted));
            ui.label(RichText::new(format!("{}", state.friends.len())).size(10.0).color(p.muted));
        });
        ui.add_space(6.0);
        for friend in &state.friends {
            egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(p.success));
                        ui.label(RichText::new(friend).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(tr(&self.settings.language, "Åbn chat", "Open chat")).clicked() { self.choose_friend_chat(friend); }
                        });
                    });
                });
            ui.add_space(4.0);
        }
        if state.friends.is_empty() {
            ui.label(RichText::new(tr(&self.settings.language, "Du har ingen kontakter endnu.", "You do not have any contacts yet.")).color(p.muted).size(13.0));
        }

        ui.add_space(18.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Opret en gruppe", "Create a group")).size(15.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Vælg et navn og de venner, der skal være med.", "Choose a name and the friends to include.")).size(12.0).color(p.secondary));
                ui.add(TextEdit::singleline(&mut self.group_name).hint_text(tr(&self.settings.language, "Gruppens navn", "Group name")).desired_width(320.0));
                ui.add_space(6.0);
                if state.friends.is_empty() {
                    ui.label(RichText::new(tr(&self.settings.language, "Tilføj først mindst én kontakt.", "Add at least one contact first.")).size(11.0).color(p.muted));
                } else {
                    ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                        for friend in &state.friends {
                            let mut checked = self.group_members.iter().any(|member| member == friend);
                            if ui.checkbox(&mut checked, friend).changed() {
                                if checked { self.group_members.push(friend.clone()); }
                                else { self.group_members.retain(|member| member != friend); }
                            }
                        }
                    });
                    ui.add_space(8.0);
                    let enabled = !self.group_name.trim().is_empty() && !self.group_members.is_empty();
                    if ui.add_enabled(enabled, egui::Button::new(tr(&self.settings.language, "Opret gruppe", "Create group"))).clicked() {
                        let body = CreateGroupBody { name: self.group_name.trim().to_owned(), members: self.group_members.clone() };
                        self.spawn_action(Method::POST, "/api/rooms/group".to_owned(), api::json_body(&body).ok());
                        self.group_name.clear();
                        self.group_members.clear();
                    }
                }
            });
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui, p: Palette) {
        widgets::section_title(ui, tr(&self.settings.language, "Indstillinger", "Settings"), tr(&self.settings.language, "Tilpas forbindelsen og appens udseende.", "Manage your connection and customize the app."));
        ui.add_space(18.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Sprog", "Language")).size(16.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Vælg sproget i appen.", "Choose the app language.")).size(12.0).color(p.secondary));
                let mut language_changed = false;
                egui::ComboBox::from_id_salt("app-language")
                    .selected_text(if self.settings.language == "en" { "English" } else { "Dansk" })
                    .show_ui(ui, |ui| {
                        language_changed |= ui.selectable_value(&mut self.settings.language, "da".to_owned(), "Dansk").changed();
                        language_changed |= ui.selectable_value(&mut self.settings.language, "en".to_owned(), "English").changed();
                    });
                if language_changed {
                    let _ = storage::save_settings(&self.settings);
                }
            });
        ui.add_space(12.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Serverforbindelse", "Server connection")).size(16.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Adressen til Super Debate-serveren.", "The address of your Super Debate server.")).size(12.0).color(p.secondary));
                ui.add_space(8.0);
                ui.add(TextEdit::singleline(&mut self.settings.server_url).desired_width(f32::INFINITY).hint_text("https://your-server.onrender.com"));
                ui.add_space(8.0);
                if ui.button(tr(&self.settings.language, "Gem serveradresse", "Save server address")).clicked() {
                    self.settings.server_url = self.settings.server_url.trim().trim_end_matches('/').to_owned();
                    match storage::save_settings(&self.settings) {
                        Ok(()) => {
                            self.set_toast(tr(&self.settings.language, "Serveradressen er gemt.", "Server address saved."));
                            if self.token.is_some() { self.start_live_updates(); self.spawn_refresh(); }
                        }
                        Err(error) => self.set_toast(error),
                    }
                }
            });
        ui.add_space(12.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Udseende", "Appearance")).size(16.0).strong());
                ui.horizontal(|ui| {
                    if ui.selectable_label(!self.dark_mode, tr(&self.settings.language, "Lyst tema", "Light mode")).clicked() {
                        self.dark_mode = false;
                        self.settings.dark_mode = false;
                        theme::apply(ui.ctx(), false);
                        let _ = storage::save_settings(&self.settings);
                    }
                    if ui.selectable_label(self.dark_mode, tr(&self.settings.language, "Mørkt tema", "Dark mode")).clicked() {
                        self.dark_mode = true;
                        self.settings.dark_mode = true;
                        theme::apply(ui.ctx(), true);
                        let _ = storage::save_settings(&self.settings);
                    }
                });
            });
        ui.add_space(12.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Opdateringer", "Updates")).size(16.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Super Debate kontrollerer GitHub Releases for nye versioner. Du bliver spurgt, før en opdatering installeres.", "Super Debate checks GitHub Releases for new versions. You are asked before an update is installed.")).size(12.0).color(p.secondary));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.update_checking, egui::Button::new(if self.update_checking { tr(&self.settings.language, "Kontrollerer…", "Checking…") } else { tr(&self.settings.language, "Søg efter opdateringer", "Check for updates") })).clicked() {
                        self.check_for_updates();
                    }
                    ui.label(RichText::new(format!("{} {}", tr(&self.settings.language, "Version", "Version"), env!("CARGO_PKG_VERSION"))).size(11.0).color(p.muted));
                });
                if let Some(error) = &self.update_error {
                    ui.label(RichText::new(error).size(11.0).color(p.danger));
                }
            });
        ui.add_space(12.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Administrator", "Administrator")).size(16.0).strong());
                let is_admin = self.bootstrap.as_ref().is_some_and(|state| state.is_admin);
                if is_admin {
                    ui.label(RichText::new(tr(&self.settings.language, "Din konto har administratorrettigheder.", "Your account has administrator privileges.")).size(12.0).color(p.success));
                } else {
                    ui.label(RichText::new(tr(&self.settings.language, "Din konto er ikke administrator.", "Your account is not an administrator.")).size(12.0).color(p.secondary));
                }
                ui.label(RichText::new(tr(&self.settings.language, "Administratorer styres i Render med miljøvariablen ADMIN_USERNAMES. Skriv brugernavne adskilt af kommaer.", "Administrators are managed in Render with the ADMIN_USERNAMES environment variable. Separate usernames with commas.")).size(12.0).color(p.secondary));
            });
        ui.add_space(12.0);
        egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border)).corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.label(RichText::new(tr(&self.settings.language, "Privatliv og opbevaring", "Privacy and storage")).size(16.0).strong());
                ui.label(RichText::new(tr(&self.settings.language, "Alle beskeder slettes automatisk og permanent 24 timer efter afsendelse. Reglen håndhæves på serveren og kan ikke slås fra i appen.", "All messages are automatically and permanently deleted 24 hours after sending. This is enforced by the server and cannot be disabled in the app.")).size(12.0).color(p.secondary));
                ui.add_space(6.0);
                ui.label(RichText::new(tr(&self.settings.language, "Din adgangskode gemmes som en Argon2-hash. Auto-login-tokenet opbevares i Windows Credential Manager.", "Your password is stored as an Argon2 hash. The auto-login token is stored in Windows Credential Manager.")).size(12.0).color(p.secondary));
                ui.add_space(6.0);
                ui.label(RichText::new(tr(&self.settings.language, "Opkald åbnes i Jitsi Meet i din browser. Linket sendes til den valgte chat.", "Calls open in Jitsi Meet in your browser. The link is sent to the selected chat.")).size(12.0).color(p.secondary));
            });
        ui.add_space(12.0);
        if ui.button(tr(&self.settings.language, "Log ud af Super Debate", "Sign out of Super Debate")).clicked() { self.logout(); }
    }

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        let p = self.palette();

        if self.server_settings_open {
            let mut open = self.server_settings_open;
            let mut save_clicked = false;
            let mut close_clicked = false;
            egui::Window::new(tr(
                &self.settings.language,
                "Serverforbindelse",
                "Server connection",
            ))
            .id(egui::Id::new("server-connection-settings"))
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(390.0);
                ui.label(RichText::new(tr(
                    &self.settings.language,
                    "Indtast adressen til din Super Debate-server.",
                    "Enter the address of your Super Debate server.",
                )).size(13.0).color(p.secondary));
                ui.add_space(8.0);
                ui.label(RichText::new(tr(
                    &self.settings.language,
                    "Serveradresse",
                    "Server address",
                )).size(12.0).strong().color(p.secondary));
                ui.add(
                    TextEdit::singleline(&mut self.server_url_input)
                        .desired_width(f32::INFINITY)
                        .hint_text("https://super-debate-api-9qh6.onrender.com"),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(tr(
                    &self.settings.language,
                    "Du kan ændre adressen senere. Brug https:// til din Render-server.",
                    "You can change this later. Use https:// for your Render server.",
                )).size(11.0).color(p.muted));
                if let Some(error) = &self.server_settings_error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(error).size(12.0).color(p.danger));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button(tr(&self.settings.language, "Annuller", "Cancel")).clicked() {
                        close_clicked = true;
                    }
                    if ui.add(
                        egui::Button::new(RichText::new(tr(
                            &self.settings.language,
                            "Gem serveradresse",
                            "Save server address",
                        )).strong().color(Color32::WHITE))
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(12)),
                    ).clicked() {
                        save_clicked = true;
                    }
                });
            });
            if save_clicked {
                self.save_server_address();
            } else {
                self.server_settings_open = open && !close_clicked;
            }
        }

        if let Some((version, notes)) = self.release_notes.clone() {
            egui::Window::new(tr(&self.settings.language, "Opdatering gennemført", "Update completed"))
                .collapsible(false).resizable(true).default_width(480.0).anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(RichText::new(format!("{} {version}", tr(&self.settings.language, "Du har opdateret til Super Debate", "You updated Super Debate to"))).size(20.0).strong());
                    ui.label(RichText::new(tr(&self.settings.language, "Her er ændringerne i denne version:", "Here is what changed in this version:")).color(p.secondary));
                    ui.add_space(8.0);
                    ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                        ui.label(if notes.trim().is_empty() { tr(&self.settings.language, "Denne version indeholder forbedringer og fejlrettelser.", "This version contains improvements and bug fixes.") } else { &notes });
                    });
                    ui.add_space(10.0);
                    if ui.button(tr(&self.settings.language, "Luk", "Close")).clicked() { self.release_notes = None; }
                });
        }
        if let Some(info) = self.update_info.clone() {
            egui::Window::new(tr(&self.settings.language, "En opdatering er klar", "An update is available"))
                .collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(390.0);
                    ui.label(RichText::new(format!("Super Debate {}", info.version)).size(20.0).strong());
                    ui.label(RichText::new(tr(&self.settings.language, "Der er en nyere version tilgængelig.", "A newer version is available.")).color(p.secondary));
                    ui.add_space(8.0);
                    ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        ui.label(if info.notes.trim().is_empty() { tr(&self.settings.language, "Denne version indeholder forbedringer og fejlrettelser.", "This version contains improvements and bug fixes.") } else { &info.notes });
                    });
                    if self.update_downloading {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| { ui.spinner(); ui.label(tr(&self.settings.language, "Henter og verificerer installationsfilen…", "Downloading and verifying the installer…")); });
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!self.update_downloading, egui::Button::new(tr(&self.settings.language, "Installer opdatering", "Install update")).fill(p.accent).corner_radius(CornerRadius::same(12))).clicked() {
                            self.install_update();
                        }
                        if ui.add_enabled(!self.update_downloading, egui::Button::new(tr(&self.settings.language, "Senere", "Later"))).clicked() {
                            self.update_info = None;
                        }
                    });
                });
        }
        if let Some(message_id) = self.confirm_delete.clone() {
            egui::Window::new(tr(&self.settings.language, "Slet besked?", "Delete message?")).collapsible(false).resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    ui.label(tr(&self.settings.language, "Beskeden slettes for alle i chatten. Det kan ikke fortrydes.", "This message will be deleted for everyone in the chat. This cannot be undone."));
                    ui.horizontal(|ui| {
                        if ui.button(tr(&self.settings.language, "Annullér", "Cancel")).clicked() { self.confirm_delete = None; }
                        if ui.add(egui::Button::new(tr(&self.settings.language, "Slet besked", "Delete message")).fill(p.danger)).clicked() {
                            self.spawn_action(Method::DELETE, format!("/api/messages/{message_id}"), None);
                            self.confirm_delete = None;
                        }
                    });
                });
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        if let Some((message, started)) = &self.toast {
            if started.elapsed() > Duration::from_secs(4) {
                self.toast = None;
                return;
            }
            egui::Area::new(egui::Id::new("super-debate-toast"))
                .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -18.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::new().fill(self.palette().surface).stroke(Stroke::new(1.0_f32, self.palette().border))
                        .corner_radius(CornerRadius::same(14)).inner_margin(Margin::symmetric(16, 11))
                        .show(ui, |ui| { ui.label(RichText::new(message).size(12.0)); });
                });
        }
    }
}

impl eframe::App for SuperDebateApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_events();
        theme::apply(ctx, self.dark_mode);
        if self.token.is_some() && self.last_refresh.elapsed() > Duration::from_secs(35) && !self.busy {
            self.spawn_refresh();
        }
        if self.token.is_none() { self.draw_auth(ctx); }
        else { self.draw_shell(ctx); }
        self.draw_server_settings_button(ctx);
        self.draw_dialogs(ctx);
        self.draw_toast(ctx);
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

fn tr<'a>(language: &str, danish: &'a str, english: &'a str) -> &'a str {
    if language == "en" { english } else { danish }
}

fn open_external_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(url);
        command
    };
    command.spawn().map(|_| ()).map_err(|error| error.to_string())
}

fn format_time(timestamp: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0)
        .map(|date| date.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_owned())
}
