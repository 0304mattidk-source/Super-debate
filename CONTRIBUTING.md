# Bidrag til Super Debate

## Før en ændring

- Hold klient, server og `crates/protocol` adskilt.
- Ændr API-modeller i `crates/protocol`, så klient og server deler samme kontrakt.
- Beskeder må aldrig få en levetid på mere end `MESSAGE_TTL_SECONDS`.
- Udløbne beskeder må hverken returneres fra API'et eller bevares i databasen.
- Gem aldrig adgangskoder eller sessions-token i klartekst.

## Lokal kontrol

```powershell
cargo fmt --all
cargo test --workspace
cargo build --release -p super-debate
cargo build --release -p super-debate-server
```

## Releases

Opdatér workspace-versionen i `Cargo.toml`, push ændringen og opret et tilsvarende tag `vX.Y.Z`. GitHub Actions bygger Windows-installationsfilen og checksum-filen.
