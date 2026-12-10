# Changelog

## [1.1.3] - 2026-12-10

### Added
- Serveradressen kan ændres fra tandhjulet på login-skærmen, før brugeren logger ind.
- Installerede klienter bruger den aktive Render-server som standard; gamle localhost-standarder migreres automatisk.
- Lucide SVG-ikoner til navigation og serverindstillinger.

### Fixed
- Login forsøger ikke længere som standard at forbinde til localhost på brugerens pc.


## [1.1.0] - 2026-12-09

### Added
- Administratorrolle styret fra Render med `ADMIN_USERNAMES` (komma-separerede brugernavne); rollen vises i appen.
- Start og deltag i lyd-/videoopkald via et unikt Jitsi Meet-link, som deles i den valgte chat.
- Dansk og engelsk sprogvalg i Indstillinger.
- Tydelige valg mellem lyst og mørkt tema.
- Brugerens leverede Super Debate-logo i appvinduet, brugerfladen og Windows-installationen.
- Ændringslog vises automatisk efter en opdatering er installeret.
- GitHub Releases indeholder både en selvstændig `SuperDebate.exe` og `SuperDebate-Setup.exe`, begge med SHA-256-kontrolfiler.

### Notes
- Der er endnu ikke et administrationspanel eller moderationsværktøjer.
- Opkald åbnes i standardbrowseren via Jitsi Meet; de er ikke indlejret i appvinduet. Alle med mødelinket kan potentielt deltage.
- Windows-programmet er en almindelig `.exe`; installationsprogrammet er en separat `Setup.exe`.
