# Abre longe da tela com ajustes a parte, passeia pelas paginas, mede o peso e fotografa a janela de verdade.
param($pasta, $segundos = 15)
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class J {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern int GetDpiForWindow(IntPtr h);
  struct R { public int a, b, c, d; }
  public static void Clique(IntPtr h, double x, double y, uint m) { double e = GetDpiForWindow(h) / 96.0; SendMessage(h, m, IntPtr.Zero, (IntPtr)(((int)(y * e) << 16) | (int)(x * e))); }
  public static void Foto(IntPtr h, string f) { R r; GetWindowRect(h, out r); using (var b = new Bitmap(r.c - r.a, r.d - r.b)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } b.Save(f); } }
}
'@
$relogio = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process "$PSScriptRoot\..\target\release\MacTask.exe" '--teste', 'fora' -PassThru
do { Start-Sleep -Milliseconds 10; $h = [J]::FindWindow('MacTask.Teste', [NullString]::Value) } until ($h -ne 0 -or $relogio.ElapsedMilliseconds -gt 5000)
"janela em $($relogio.ElapsedMilliseconds) ms"
function Medir($nome) { $p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep $segundos; $p.Refresh(); $c = ($p.TotalProcessorTime.TotalMilliseconds - $a) / $segundos / 10 / [Environment]::ProcessorCount; '{0}: CPU {1:n2}% do total, memoria privada {2:n1} MB, conjunto {3:n1} MB, {4} identificadores' -f $nome, $c, ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB), $p.HandleCount }
Start-Sleep 3
Medir 'Processos'
foreach ($i in 0..5) { [J]::Clique($h, 60, 70 + 36 * $i, 0x201); Start-Sleep -Milliseconds 900; [J]::Foto($h, "$pasta\real-$i.png") }
# Menu e submenu de prioridade em Detalhes, so para ver; Esc fecha.
[J]::Clique($h, 60, 70 + 36 * 4, 0x201); [J]::Clique($h, 330, 160, 0x204); [J]::Foto($h, "$pasta\real-menu.png"); [void][J]::SendMessage($h, 0x100, [IntPtr]27, [IntPtr]0)
[J]::Clique($h, 60, 70 + 36 * 1, 0x201)
Medir 'Desempenho'
[void][J]::SendMessage($h, 0x112, [IntPtr]0xF020, [IntPtr]0)
Medir 'Minimizado'
"responde: $($p.Responding)"
# O X so esconde; o icone traz de volta; Sair fecha.
[void][J]::PostMessage($h, 0x10, [IntPtr]0, [IntPtr]0); Start-Sleep 1
"X: visivel $([J]::IsWindowVisible($h)), vivo $(-not $p.HasExited)"
Medir 'Na bandeja'
[void][J]::PostMessage($h, 0x8003, [IntPtr]0, [IntPtr]0x202); Start-Sleep 2
"icone: visivel $([J]::IsWindowVisible($h))"; [J]::Foto($h, "$pasta\real-volta.png")
[void][J]::PostMessage($h, 0x8004, [IntPtr]0, [IntPtr]0)
if ($p.WaitForExit(3000)) { "fechou com codigo $($p.ExitCode)" } else { 'NAO FECHOU' }
