# Passa as fotos de --foto para PNG.
param($pasta)
Add-Type -AssemblyName System.Drawing
Get-ChildItem $pasta -Filter *.bmp | ForEach-Object { $i = [Drawing.Image]::FromFile($_.FullName); $i.Save(($_.FullName -replace 'bmp$', 'png'), [Drawing.Imaging.ImageFormat]::Png); $i.Dispose(); Remove-Item $_.FullName }
