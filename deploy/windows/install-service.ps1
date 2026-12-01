# Installe RustMusic Server comme service Windows (PowerShell administrateur).
#   .\install-service.ps1 -Binary "C:\RustMusic\rustmusic-server.exe"
# Le service tourne sous LocalService ; sa base est dans C:\ProgramData\RustMusic.
param(
    [Parameter(Mandatory = $true)][string]$Binary,
    [string]$DataDir = "$env:ProgramData\RustMusic",
    [int]$Port = 3000
)

New-Item -ItemType Directory -Force $DataDir | Out-Null
# LocalService doit pouvoir écrire sa base, ses pochettes et ses journaux
icacls $DataDir /grant "NT AUTHORITY\LocalService:(OI)(CI)M" | Out-Null

New-Service -Name "RustMusicServer" -DisplayName "RustMusic Server" `
    -BinaryPathName "`"$Binary`"" -StartupType Automatic | Out-Null
# Compte de service sans mot de passe : LocalService
sc.exe config RustMusicServer obj= "NT AUTHORITY\LocalService" | Out-Null

# Variables propres au service (registre : Environment du service)
$key = "HKLM:\SYSTEM\CurrentControlSet\Services\RustMusicServer"
New-ItemProperty -Path $key -Name Environment -PropertyType MultiString -Force -Value @(
    "APP_ENV=production",
    "PORT=$Port",
    "DB_NAME=$DataDir\rustmusic-server.db"
) | Out-Null

Start-Service RustMusicServer
Write-Host "RustMusic Server démarré : http://localhost:$Port"
