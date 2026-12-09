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
    exit 0
}
if ($LASTEXITCODE -ne 1) {
    throw 'Kunne ikke kontrollere Git-diff.'
}

Invoke-Git -Arguments @('-C', $destination, 'commit', '-m', 'Add Super Debate Rust Windows chat app')
Write-Host 'Pusher ændringer til GitHub. Git Credential Manager kan bede dig logge ind...' -ForegroundColor Cyan
Invoke-Git -Arguments @('-C', $destination, 'push', 'origin', 'main')

Write-Host ''
Write-Host 'Super Debate er nu publiceret på GitHub:' -ForegroundColor Green
Write-Host 'https://github.com/0304mattidk-source/Super-debate'
Write-Host "Arbejdskopien ligger i: $destination"
