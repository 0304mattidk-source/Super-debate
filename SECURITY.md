# Sikkerhed

- Brug Argon2id til adgangskodehashing. Send aldrig adgangskoder til logs.
- Sessionstokens gemmes som SHA-256-hashes i databasen; klienten gemmer tokenet i Windows Credential Manager.
- Brug HTTPS/WSS og en stærk, privat `INVITE_CODE` i produktion.
- `DATABASE_URL` og `INVITE_CODE` skal være secrets på hostingplatformen — ikke commits i repoet.
- Beskeder slettes permanent efter 24 timer. Der er ingen besked-undtagelse i Rust-versionen.

Rapportér sårbarheder via GitHubs private Security Advisory-funktion for repository, hvis den er slået til. Opret ikke en offentlig issue med aktive credentials eller personlige data.
