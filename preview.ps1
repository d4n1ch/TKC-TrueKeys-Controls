# Preview the same polygon list passed to the game's tk_draw. No game needed.
param([int]$Page = 0, [ValidateSet('Categories','Settings','Edit','Middle','Bottom')][string]$Mode = 'Categories')
$suffix = if ($Mode -eq 'Categories') { '' } else { "-$Mode" }
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$culture = [System.Globalization.CultureInfo]::InvariantCulture
$canvas = [System.Drawing.Bitmap]::new(1160,834)
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.SmoothingMode = 'AntiAlias'
$graphics.TranslateTransform(-380,-123)
foreach ($line in Get-Content -LiteralPath "$PSScriptRoot\target\panel-$Page$suffix.txt") {
    $parts = $line -split ',M,'
    $rgb = [int]($parts[0].Split(',')[0])
    $brush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255,$rgb -shr 16,($rgb -shr 8) -band 255,$rgb -band 255))
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    foreach ($shape in $parts[1..($parts.Length-1)]) {
        $nums = $shape.Split(',')
        $points = [System.Collections.Generic.List[System.Drawing.PointF]]::new()
        for ($i=0; $i -lt $nums.Length; $i+=2) {
            $points.Add([System.Drawing.PointF]::new([single]::Parse($nums[$i],$culture),[single]::Parse($nums[$i+1],$culture)))
        }
        $path.AddPolygon($points.ToArray())
    }
    $graphics.FillPath($brush,$path)
    $path.Dispose()
    $brush.Dispose()
}
$canvas.Save("$PSScriptRoot\target\tkc-$Page$suffix.png",[System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$canvas.Dispose()
