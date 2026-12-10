# Super Debate

**En ny, letvægts chat til Windows — skrevet i Rust.**

Super Debate er den Rust-baserede efterfølger til Besked / Master Debate. Appen er bygget som en selvstændig Windows-klient med en separat Rust-server og PostgreSQL-database. Brugerfladen bruger et roligt, Apple-inspireret designsprog med superellipse-hjørner (squircles), en tydelig samtaleliste og en fokuseret chatflade.

## Det virker i denne version

- Opret konto med invitationskode, log ind og log ud.
- Sikker adgangskode-hashing med Argon2id og 30-dages sessioner.
- Auto-login-token opbevares i Windows Credential Manager — ikke i en almindelig tekstfil.
- Venneanmodninger, private samtaler og gruppechats (op til 20 medlemmer).
- Send, redigér, slet og reager på tekstbeskeder.
- Live-opdateringer via WebSocket og automatisk genforbindelse.
- PostgreSQL gemmer konti, relationer, chats, beskeder og reaktioner.
- **Alle beskeder udløber præcis 24 timer efter afsendelse og slettes permanent af serveren.** Der er ingen "gem besked"-undtagelse i denne version. API'et viser heller ikke udløbne beskeder, selv hvis oprydningsjobbet endnu ikke har kørt.
- Appen kontrollerer GitHub Releases for opdateringer. Før installation kontrolleres installationsfilens SHA-256-checksum.
- Lyst og mørkt tema, dansk og engelsk sprogvalg, skjul sidepanel, søg i chats og et vindue, der kan ændres i størrelse.
- Administratorrolle styret af Render-miljøvariablen `ADMIN_USERNAMES` (kommaseparerede brugernavne). Rollen vises i appen; et egentligt administrations-/moderationspanel er ikke med endnu.
- Lyd-/videoopkald via Jitsi Meet i standardbrowseren; opkaldslink deles automatisk i den valgte chat. Mødelinket fungerer som adgang, så del det kun med de ønskede deltagere.
- Din Super Debate-logo-fil bruges i appvinduet, brugerfladen og installationsprogrammet.
- Efter installation af en opdatering vises release-noterne automatisk ved næste start.

Billeder/filer, afstemninger, Gemini-integration og systembakke er ikke med i denne udgave endnu. Opkald starter i Jitsi Meet via browseren og er derfor ikke indlejret i appvinduet.

## Teknologi

| Del | Teknologi |
|---|---|
| Windows-app | Rust, `eframe` / `egui` |
| API og realtime | Rust, Axum, WebSocket, Tokio |
| Database | PostgreSQL via SQLx |
| Adgangskoder | Argon2id |
| Auto-login | Windows Credential Manager via `keyring` |
| Opdateringer | GitHub Releases + SHA-256 |
| Windows-installation | Inno Setup |
| Gratis hosting-opsætning | Render Free + Neon Free (eksterne tjenester med begrænsninger) |

## Publicér kildekoden til GitHub

Når ZIP-filen er pakket ud på Windows, kan du dobbeltklikke på `Publish-to-GitHub.cmd`. Scriptet kloner `0304mattidk-source/Super-debate`, kopierer projektfilerne, opretter et normalt commit og pusher til `main`. Derefter opretter det det matchende versionstag (`v1.1.0` i denne pakke), hvilket starter Windows-buildet og frigivelsen automatisk. Det bruger ikke force-push og bevarer repositoryets eksisterende `.git`-mappe og `LICENSE`. Git for Windows skal være installeret, og du skal have skriveadgang til repoet; Git Credential Manager håndterer login ved push.

## Kør lokalt

Krav: Rust stable, Cargo og Docker Desktop.

1. Start API og lokal PostgreSQL:

   ```powershell
   docker compose up --build
   ```

   Serveren lytter på `http://localhost:10000`. Klienten bruger denne lokale adresse som sikker standard, så den ikke sender loginoplysninger til en endnu ikke opsat cloud-server. Den lokale invitationskode i `docker-compose.yml` er `local-invite-change-me` — brug kun den til lokal udvikling. Standardadministratoren til lokal test er `localadmin` (du skal oprette kontoen med det brugernavn).

2. Start Windows-klienten i en anden terminal:

   ```powershell
   cargo run --release -p super-debate
   ```

3. Åbn **Indstillinger** i appen, og sæt serveradressen til `http://localhost:10000`, hvis den ikke allerede er valgt. Opret derefter en konto med den lokale invitationskode.

PostgreSQL-data gemmes i Docker-volumen `super-debate-postgres`. Brug `docker compose down -v` for at slette den lokale database permanent.

## Gratis hosting

Projektet indeholder `Dockerfile` og `render.yaml` til API-serveren. `render.yaml` opretter en gratis Render Web Service, men selve databasen oprettes separat på Neon.

1. Opret et gratis PostgreSQL-projekt på [Neon](https://neon.tech/), og kopier forbindelsesstrengen med SSL aktiveret.
2. Forbind GitHub-repoet til [Render](https://render.com/) og deploy `render.yaml`.
3. Angiv disse miljøvariabler på Render-servicen:
   - `DATABASE_URL`: Neon-forbindelsesstrengen.
   - `INVITE_CODE`: en ny, privat invitationskode på mindst 16 tilfældige tegn.
   - `ADMIN_USERNAMES`: administratorernes brugernavne, adskilt af kommaer, fx `matti,moderator1`. Brugernavne normaliseres til små bogstaver.
   - `RUST_LOG`: `info` (valgfri; findes allerede i `render.yaml`).

   Redigér `ADMIN_USERNAMES` i Render Dashboard → din service → Environment, og genstart/deploy servicen for at ændre administratorlisten. Administratorrollen vises på kontoen, men administrationsfunktioner som at blokere brugere eller moderere indhold er ikke implementeret i denne udgave.
4. Når Render har oprettet servicen, skal klientens serveradresse ændres under Indstillinger til den faktiske HTTPS-URL, som Render viser for servicen (fx `https://super-debate-api.onrender.com`). Brug aldrig en URL, før du har bekræftet, at den tilhører din egen deployment.

Gratis hosting er ikke det samme som ubegrænset hosting: gratis services kan have kvoter, pauser ved inaktivitet, begrænset databaseplads og ændrede vilkår. Render Free kan sove efter inaktivitet, så første forbindelse efter en pause kan tage længere tid. Neon Free har også brugsgrænser. Beskeder ligger i PostgreSQL — ikke på Render-instansens midlertidige disk — så de overlever genstart af API-servicen, indtil deres 24-timers udløb.

## Byg en Windows-installationsfil

Den normale build af klienten er:

```powershell
cargo build --release -p super-debate
```

På Windows giver dette den selvstændige GUI-fil `target\release\super-debate.exe` (uden et ekstra konsolvindue i release-buildet).

En installer oprettes via GitHub Actions, når du pusher et versions-tag:

1. Opdatér `version` i `[workspace.package]` i `Cargo.toml` og tilføj en tilsvarende sektion øverst i `CHANGELOG.md`.
2. Commit og push ændringen til `main`.
3. Opret og push et matchende tag (`vX.Y.Z`).

Workflowet bygger klienten på Windows, pakker den med Inno Setup og udgiver både `SuperDebate.exe` og `SuperDebate-Setup.exe` samt SHA-256-filer på GitHub Releases. Klienten opdager den nye release, spørger brugeren og verificerer checksum før installation. Efter genstart vises release-noterne én gang.

Release indeholder to Windows-programmer: `SuperDebate.exe` (den selvstændige klient) og `SuperDebate-Setup.exe` (installationsprogrammet). Begge uploades med SHA-256-kontrolfiler. Den automatiske opdateringsfunktion bruger installationsprogrammet, så den kan lukke den gamle app og installere den nye version.

Installationsfilen er ikke digitalt signeret. Windows SmartScreen kan derfor vise en advarsel ved første installation; det er ikke det samme som en fejl i checksum-kontrollen.

## API-endpoints

| Metode | Endpoint | Formål |
|---|---|---|
| `GET` | `/health` | Health check |
| `POST` | `/api/auth/signup` | Opret konto |
| `POST` | `/api/auth/login` | Log ind |
| `POST` | `/api/auth/logout` | Afslut session |
| `GET` | `/api/bootstrap` | Hent kontakter, chats og beskeder |
| `GET` | `/api/events` | WebSocket-liveopdateringer (`Authorization: Bearer …`) |
| `POST` | `/api/friends/request` | Send venneanmodning |
| `POST` | `/api/friends/respond` | Acceptér/afvis anmodning |
| `POST` | `/api/rooms/group` | Opret gruppe |
| `POST` | `/api/rooms/{id}/messages` | Send besked |
| `PATCH` / `DELETE` | `/api/messages/{id}` | Redigér/slet egen besked |
| `POST` | `/api/messages/{id}/reactions` | Slå reaktion til/fra |

Alle API-kald efter login kræver `Authorization: Bearer <token>`. WebSocket bruger samme `Authorization`-header som API'et, så sessionstokenet ikke placeres i URL'en. Brug altid HTTPS/WSS i produktion.

## Projektstruktur

```text
apps/
  client/       Windows desktop-klient (egui)
  server/       Axum API, WebSocket og PostgreSQL-migrationer
crates/
  protocol/     Delte request-, response- og datamodeller
installer/      Inno Setup-definition
.github/        CI- og release-workflows
Dockerfile      Produktionsimage til API-serveren
render.yaml     Gratis Render-service
```

## Designprincipper

Designet følger Apple Design Skill som designreference, oversat til en native Rust/egui-Windows-app. Se [`docs/design-system.md`](docs/design-system.md) for de konkrete HIG-referencer og valg.

## Licens

MIT — se [`LICENSE`](LICENSE).
