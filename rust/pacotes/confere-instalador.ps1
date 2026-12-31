# Instala a 1.7.0 e atualiza por cima, em silêncio. Falha se a nova não ficar no lugar, a antiga sobrar ou o app não abrir.
param([string]$Setup)
$ErrorActionPreference = 'Stop'
$old = "$env:RUNNER_TEMP\antiga.exe"
gh release download v1.7.0 --repo $env:GITHUB_REPOSITORY --pattern '*-Setup-*.exe' --output $old
Start-Process $old '/S' -Wait
$dir = (Get-ItemProperty 'HKCU:\Software\a085f4ec-f79d-5fe3-aaab-966be30c6941').InstallLocation
if (-not (Test-Path "$dir\AnaliseDePartidas.exe")) { throw 'a 1.7.0 não instalou' }

Start-Process (Resolve-Path $Setup) '/S --updated --force-run' -Wait
$new = "$env:LOCALAPPDATA\Programs\Analise de Partidas"
if (-not (Test-Path "$new\AnaliseDePartidas.exe")) { throw 'a versão nova não está no lugar' }
if (Test-Path "$dir\AnaliseDePartidas.exe") { throw 'a 1.7.0 não foi removida' }
if (-not (Get-ChildItem ([Environment]::GetFolderPath('Desktop')) -Filter '*Partidas.lnk')) { throw 'sem atalho na área de trabalho' }
Start-Sleep 10
$app = Get-Process AnaliseDePartidas -ErrorAction SilentlyContinue
if (-not $app -or $app.Path -ne "$new\AnaliseDePartidas.exe") { throw 'o app não abriu depois de atualizar' }

# com o app fechando, como na atualização da 2.x
Start-Job { Start-Sleep 3; Stop-Process -Name AnaliseDePartidas -Force } | Out-Null
Start-Process (Resolve-Path $Setup) '/S --force-run' -Wait
Start-Sleep 5
if (-not (Get-Process AnaliseDePartidas -ErrorAction SilentlyContinue)) { throw 'o app não reabriu' }
Stop-Process -Name AnaliseDePartidas -Force
Start-Sleep 1
Start-Process "$new\Desinstalar.exe" '/S' -Wait
Start-Sleep 5
if (Test-Path "$new\AnaliseDePartidas.exe") { throw 'a desinstalação deixou o app' }
Write-Output 'Instalação, atualização e desinstalação conferidas.'
