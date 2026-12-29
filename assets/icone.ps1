# Refaz o logo.ico a partir do mesmo desenho do logo.svg.
Add-Type -AssemblyName PresentationCore, WindowsBase
$pngs = foreach ($s in 16, 20, 24, 32, 48, 64, 256) {
    $v = New-Object Windows.Media.DrawingVisual; $d = $v.RenderOpen()
    $d.PushTransform((New-Object Windows.Media.ScaleTransform ($s / 256), ($s / 256)))
    $c = [Windows.Media.ColorConverter]
    $g = New-Object Windows.Media.LinearGradientBrush $c::ConvertFromString('#4FD8EB'), $c::ConvertFromString('#0079B8'), 90
    $d.DrawRoundedRectangle($g, $null, (New-Object Windows.Rect 8, 8, 240, 240), 56, 56)
    $p = New-Object Windows.Media.Pen ([Windows.Media.Brushes]::White), 22
    $p.StartLineCap = $p.EndLineCap = $p.LineJoin = 'Round'
    $d.DrawGeometry($null, $p, [Windows.Media.Geometry]::Parse('M46,134H84L106,78L144,186L168,134H210')); $d.Close()
    $b = New-Object Windows.Media.Imaging.RenderTargetBitmap $s, $s, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32); $b.Render($v)
    $e = New-Object Windows.Media.Imaging.PngBitmapEncoder; $e.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($b))
    $m = New-Object IO.MemoryStream; $e.Save($m); , @($s, $m.ToArray())
}
$o = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $o
$w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]$pngs.Count); $at = 6 + 16 * $pngs.Count
foreach ($p in $pngs) {
    $w.Write([byte]($p[0] % 256)); $w.Write([byte]($p[0] % 256)); $w.Write([int16]0); $w.Write([int16]1); $w.Write([int16]32)
    $w.Write([int]$p[1].Length); $w.Write([int]$at); $at += $p[1].Length
}
foreach ($p in $pngs) { $w.Write([byte[]]$p[1]) }
[IO.File]::WriteAllBytes("$PSScriptRoot\logo.ico", $o.ToArray())
