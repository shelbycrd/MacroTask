# Generate the original MacroTask mark as multi-resolution PNG-backed Windows ICO.
# No third-party libraries or build-time image generation required.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
function Point([float]$x, [float]$y) { [Drawing.PointF]::new($x,$y) }
function Render-Icon([int]$size) {
    $bitmap = [Drawing.Bitmap]::new($size,$size,[Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bitmap)
    $g.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([Drawing.Color]::Transparent)
    $g.ScaleTransform($size/256.0,$size/256.0)
    $tile = [Drawing.Drawing2D.GraphicsPath]::new()
    $r = 48
    $tile.AddArc(8,8,$r*2,$r*2,180,90)
    $tile.AddArc(248-$r*2,8,$r*2,$r*2,270,90)
    $tile.AddArc(248-$r*2,248-$r*2,$r*2,$r*2,0,90)
    $tile.AddArc(8,248-$r*2,$r*2,$r*2,90,90)
    $tile.CloseFigure()
    $blue = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(255,40,100,215))
    $white = [Drawing.SolidBrush]::new([Drawing.Color]::White)
    $arc = [Drawing.Pen]::new([Drawing.Color]::White,17)
    $arc.StartCap = [Drawing.Drawing2D.LineCap]::Round
    $arc.EndCap = [Drawing.Drawing2D.LineCap]::Round
    $g.FillPath($blue,$tile)
    # Open circular arrow, with the gap on the right and an inward play glyph.
    $g.DrawArc($arc,60,60,136,136,34,286)
    $g.FillPolygon($white,[Drawing.PointF[]]@((Point 188 54),(Point 207 98),(Point 161 92)))
    $g.FillPolygon($white,[Drawing.PointF[]]@((Point 108 91),(Point 108 165),(Point 166 128)))
    $mem = [IO.MemoryStream]::new()
    $bitmap.Save($mem,[Drawing.Imaging.ImageFormat]::Png)
    $png = $mem.ToArray()
    $mem.Dispose(); $arc.Dispose(); $white.Dispose(); $blue.Dispose(); $tile.Dispose(); $g.Dispose(); $bitmap.Dispose()
    return ,$png
}
$sizes = @(16,24,32,48,128)
$frames = @($sizes | ForEach-Object { ,(Render-Icon $_) })
$stream = [IO.File]::Create((Join-Path $PSScriptRoot 'MacroTask.ico'))
$writer = [IO.BinaryWriter]::new($stream)
try {
    $writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16*$sizes.Count
    for ($i=0; $i -lt $sizes.Count; $i++) {
        $dim = [byte]($sizes[$i] % 256)
        $writer.Write($dim); $writer.Write($dim); $writer.Write([byte]0); $writer.Write([byte]0)
        $writer.Write([uint16]1); $writer.Write([uint16]32)
        $writer.Write([uint32]$frames[$i].Length); $writer.Write([uint32]$offset)
        $offset += $frames[$i].Length
    }
    foreach ($frame in $frames) { $writer.Write([byte[]]$frame) }
} finally { $writer.Dispose() }
