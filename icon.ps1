Add-Type -AssemblyName System.Drawing
$frames=@()
foreach($size in 16,20,24,32,40,48,64,128,256){
$b=[Drawing.Bitmap]::new(256,256);$g=[Drawing.Graphics]::FromImage($b);$g.SmoothingMode='AntiAlias'
$p=[Drawing.Drawing2D.GraphicsPath]::new()
foreach($a in @(@(4,4,180),@(144,4,270),@(144,144,0),@(4,144,90))){$p.AddArc($a[0],$a[1],108,108,$a[2],90)}
$p.CloseFigure();$g.FillPath([Drawing.Drawing2D.LinearGradientBrush]::new([Drawing.Rectangle]::new(0,0,256,256),[Drawing.Color]::FromArgb(32,63,103),[Drawing.Color]::FromArgb(24,15,58),55.0),$p)
for($i=0;$i -lt 5;$i++){
$pen=[Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml(@('#52ecff','#60f7ee','#a6ffff','#aabaff','#cb93ff')[$i]),27)
$pen.StartCap=$pen.EndCap='Round'
$h=@(22,52,78,39,19)[$i];$g.DrawLine($pen,(44+42*$i),(128-$h),(44+42*$i),(128+$h));$pen.Dispose()
}
$small=[Drawing.Bitmap]::new($size,$size);$gr=[Drawing.Graphics]::FromImage($small);$gr.InterpolationMode='HighQualityBicubic';$gr.DrawImage($b,0,0,$size,$size)
$ms=[IO.MemoryStream]::new();$small.Save($ms,[Drawing.Imaging.ImageFormat]::Png);$frames+=,@($size,$ms.ToArray());if($size -eq 128){$small.Save("$PWD\icon.png",[Drawing.Imaging.ImageFormat]::Png)}
$gr.Dispose();$small.Dispose();$g.Dispose();$b.Dispose()
}
$writer=[IO.BinaryWriter]::new([IO.File]::Create("$PWD\star.ico"))
$writer.Write([int]65536);$writer.Write([int16]$frames.Count);$off=6+16*$frames.Count
foreach($a in $frames){$writer.Write([int](($a[0]%256)*257));$writer.Write([int16]1);$writer.Write([int16]32);$writer.Write([int]$a[1].Length);$writer.Write([int]$off);$off+=$a[1].Length}
foreach($a in $frames){$writer.Write([byte[]]$a[1])};$writer.Close()
