# Instala e remove de verdade em uma pasta de testes, com a janela longe da tela e sem tocar no MacTask do computador.
param($pasta)
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class K {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] static extern IntPtr PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern int GetDpiForWindow(IntPtr h);
  struct R { public int a, b, c, d; }
  public static void Clique(IntPtr h, double x, double y) {
    // Longe da tela o Windows nao pinta, e os botoes nascem na pintura.
    using (var b = new Bitmap(1, 1)) using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); }
    double e = GetDpiForWindow(h) / 96.0; PostMessage(h, 0x202, IntPtr.Zero, (IntPtr)(((int)(y * e) << 16) | (int)(x * e))); }
  public static void Foto(IntPtr h, string f) { R r; GetWindowRect(h, out r); using (var b = new Bitmap(r.c - r.a, r.d - r.b)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } b.Save(f); } }
}
'@
$env:MACTASK_SETUP_TESTE = "$pasta\base"
function Abrir($exe, $args_) { $script:p = if ($args_) { Start-Process $exe $args_ -PassThru } else { Start-Process $exe -PassThru }; for ($i = 0; $i -lt 100; $i++) { Start-Sleep -Milliseconds 50; $h = [K]::FindWindow('MacTask.Instalador', [NullString]::Value); if ($h -ne 0) { break } }; Start-Sleep -Milliseconds 400; $h }
function Estado { "app $(Test-Path "$pasta\base\local\MacTask\MacTask.exe"), menu $(Test-Path "$pasta\base\menu\MacTask.lnk"), mesa $(Test-Path "$pasta\base\mesa\MacTask.lnk"), registro $(Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MacTask-teste'), inicio $($null -ne (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').'MacTask-teste')" }
$h = Abrir "$PSScriptRoot\..\saida\MacTask-Instalador.exe"
[K]::Clique($h, 404, 304); Start-Sleep -Milliseconds 400; [K]::Foto($h, "$pasta\janela-opcoes.png")
[K]::Clique($h, 516, 412); Start-Sleep 3; [K]::Foto($h, "$pasta\janela-fim.png")
"instalado: $(Estado)"
[K]::Clique($h, 242, 412); "fechou: $($p.WaitForExit(3000))"
$h = Abrir "$pasta\base\local\MacTask\MacTask.exe" '--remover'
[K]::Clique($h, 516, 412); Start-Sleep 3; [K]::Foto($h, "$pasta\janela-removido.png")
"removido: $(Estado), pasta $(Test-Path "$pasta\base\local\MacTask")"
[K]::Clique($h, 320, 412); "fechou: $($p.WaitForExit(3000))"
Remove-Item "$env:TEMP\MacTask-removido-$($p.Id).exe" -ErrorAction SilentlyContinue
