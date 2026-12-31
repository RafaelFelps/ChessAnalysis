# Abre o portátil como uma pessoa faria e fotografa a tela. Uso: janela.ps1 <executável> <pasta das imagens>
param([string]$App, [string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name Api -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
'@
function Click($x, $y) {
  [void][Win.Api]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 200
  [Win.Api]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Win.Api]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
function Photo($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $img = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($img); $g.CopyFromScreen(0, 0, 0, 0, $img.Size)
  $img.Save((Join-Path (Resolve-Path $Out) "$name.png"))
  # cópia pequena no log, para conferir a tela sem baixar o artefato
  $small = New-Object System.Drawing.Bitmap $img, ([int]($b.Width * 0.7)), ([int]($b.Height * 0.7))
  $mem = New-Object System.IO.MemoryStream; $small.Save($mem, [System.Drawing.Imaging.ImageFormat]::Jpeg)
  "FOTO $name $([Convert]::ToBase64String($mem.ToArray()))"
  $g.Dispose(); $img.Dispose(); $small.Dispose()
}

$clock = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $App -PassThru
while ([Win.Api]::FindWindow('Static', 'Abrindo Análise de Partidas') -eq [IntPtr]::Zero) {
  if ($clock.Elapsed.TotalSeconds -gt 30) { throw 'O aviso de abertura não apareceu' }
  Start-Sleep -Milliseconds 20
}
"Aviso de abertura em $($clock.Elapsed.TotalSeconds) s"
Start-Sleep -Milliseconds 600; Photo '0-aviso'
do {
  if ($clock.Elapsed.TotalSeconds -gt 60) { throw 'A janela não abriu em 60 segundos' }
  Start-Sleep -Milliseconds 100
  $h = [Win.Api]::FindWindow('Window Class', 'Análise de Partidas')
} until ([Win.Api]::IsWindowVisible($h))
"Janela aberta em $($clock.Elapsed.TotalSeconds) s"
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"Tela: $($b.Width)x$($b.Height)"
Start-Sleep -Milliseconds 500
if ([Win.Api]::FindWindow('Static', 'Abrindo Análise de Partidas') -ne [IntPtr]::Zero) { throw 'O aviso de abertura não sumiu' }
[void][Win.Api]::SetWindowPos($h, [IntPtr](-1), 0, 0, 1024, 720, 0x40) # sempre na frente: o console do servidor cobria a janela
[void][Win.Api]::SetForegroundWindow($h)
Start-Sleep 5; Photo '1-busca'

Click 400 450; [System.Windows.Forms.SendKeys]::SendWait('hikaru{ENTER}')
Start-Sleep 15; Photo '2-lista'
# três partidas ao mesmo tempo: todas precisam andar
Click 500 350; Start-Sleep 3
Click 720 184; Start-Sleep 1; Click 500 461; Start-Sleep 3
Click 720 184; Start-Sleep 1; Click 500 529; Start-Sleep 3; Photo '3-tres-abas'
Start-Sleep 15; Photo '4-tres-abas-15s'
Start-Sleep 25; Photo '5-tres-abas-40s'
[System.Windows.Forms.SendKeys]::SendWait('{RIGHT}{RIGHT}{RIGHT}'); Start-Sleep 1; Photo '6-lances'
[void][Win.Api]::SetCursorPos(780, 640); Start-Sleep 1; [void][Win.Api]::SetCursorPos(790, 640); Start-Sleep 1; Photo '7-grafico'

$second = Start-Process $App -PassThru
if (-not $second.WaitForExit(10000)) { throw 'A segunda janela deveria fechar sozinha' }
$engine = Join-Path $env:APPDATA 'analise-de-partidas-rust/stockfish-19.exe'
if (-not (Test-Path $engine)) { throw 'O motor não foi gravado' }
$p.Refresh(); if ($p.HasExited) { throw 'O app fechou sozinho' }
Get-Process stockfish-19 | Format-Table Id, CPU
[void][Win.Api]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 3
if (Get-Process stockfish-19 -ErrorAction SilentlyContinue) { throw 'O motor ficou aberto depois de fechar o app' }
'Tudo certo'
