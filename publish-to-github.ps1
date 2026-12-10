$ErrorActionPreference = 'Stop'

$repository = 'https://github.com/0304mattidk-source/Super-debate.git'
$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$destination = Join-Path $env:TEMP ("Super-Debate-publish-" + [guid]::NewGuid().ToString('N'))

function Invoke-Git {
    param([string[]]$Arguments)
    & git @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Git-kommandoen fejlede (exit code $LASTEXITCODE): git $($Arguments -join ' ')"
    }
}

if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    throw 'Git blev ikke fundet. Installér Git for Windows fra https://git-scm.com/download/win og kør scriptet igen.'
}

Write-Host 'Henter Super-debate-repository...' -ForegroundColor Cyan
Invoke-Git -Arguments @('clone', '--branch', 'main', $repository, $destination)

# Giv committet en lokal standardidentitet, hvis Git ikke allerede er konfigureret på pc'en.
& git -C $destination config user.name 'Super Debate Publisher'
& git -C $destination config user.email 'super-debate@users.noreply.github.com'

Write-Host 'Kopierer projektfiler uden at ændre .git eller overskrive licensfilen...' -ForegroundColor Cyan
$items = Get-ChildItem -LiteralPath $projectRoot -Force | Where-Object { $_.Name -ne '.git' }
foreach ($item in $items) {
    $target = Join-Path $destination $item.Name
    if ($item.Name -eq 'LICENSE' -and (Test-Path -LiteralPath $target)) { continue }
    if ($item.PSIsContainer) {
        & robocopy $item.FullName $target /E /R:2 /W:1 /XD '.git'
        if ($LASTEXITCODE -ge 8) {
            throw "Kopiering af '$($item.Name)' fejlede (robocopy exit code $LASTEXITCODE)."
        }
        $global:LASTEXITCODE = 0
    } else {
        Copy-Item -LiteralPath $item.FullName -Destination $target -Force
    }
}

Invoke-Git -Arguments @('-C', $destination, 'add', '-A')
& git -C $destination diff --cached --quiet
if ($LASTEXITCODE -eq 0) {
    Write-Host 'Repository har allerede de samme filer. Ingen commit er nødvendig.' -ForegroundColor Yellow
} elseif ($LASTEXITCODE -eq 1) {
    Invoke-Git -Arguments @('-C', $destination, 'commit', '-m', 'Add Super Debate Rust Windows chat app')
    Write-Host 'Pusher ændringer til GitHub. Git Credential Manager kan bede dig logge ind...' -ForegroundColor Cyan
    Invoke-Git -Arguments @('-C', $destination, 'push', 'origin', 'main')
} else {
    throw 'Kunne ikke kontrollere Git-diff.'
}

# Push the matching version tag too; this starts the Windows release build.
$cargoToml = Get-Content (Join-Path $projectRoot 'Cargo.toml') -Raw
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $workspaceVersion = $Matches[1]
} else {
    throw 'Kunne ikke finde workspace-versionen i Cargo.toml.'
}
$tag = "v$workspaceVersion"
$remoteTag = & git -C $destination ls-remote --tags origin "refs/tags/$tag"
if ($LASTEXITCODE -ne 0) { throw 'Kunne ikke kontrollere, om versionstagget allerede findes.' }
if ([string]::IsNullOrWhiteSpace(($remoteTag | Out-String).Trim())) {
    Invoke-Git -Arguments @('-C', $destination, 'tag', '-a', $tag, '-m', "Super Debate $tag")
    Invoke-Git -Arguments @('-C', $destination, 'push', 'origin', $tag)
    Write-Host "Versions-tag $tag er sendt. GitHub Actions bygger nu EXE og Setup.exe til Releases." -ForegroundColor Cyan
} else {
    Write-Host "Tagget $tag findes allerede; oprettede ikke en ny release." -ForegroundColor Yellow
}

Write-Host ''
Write-Host 'Super Debate-kildekoden er publiceret på GitHub:' -ForegroundColor Green
Write-Host 'https://github.com/0304mattidk-source/Super-debate'
Write-Host "Arbejdskopien ligger i: $destination"
