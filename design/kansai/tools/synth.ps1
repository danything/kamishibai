# TSV の型で、台本の文を関西のアクセントにして合成し、1 つの WAV につなぐ
#   ./synth.ps1 -Tsv design\kansai\01.tsv -Manifest delica\build\01\voice\raw\manifest.json -Keys '^s0[1-3]-' -Variant b2-2 -Out ...\scene01-03.wav
param(
  [string]$Tsv, [string]$Manifest, [string]$Keys, [string]$Variant = 'b2-2', [string]$Out,
  [string]$JsonDir = '',                       # 書き換えた AudioQuery を置く所 (空なら置かない)
  [string]$Engine = 'http://localhost:18521',
  [double]$GapSentence = 0.45, [double]$GapScene = 1.0
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'kana.ps1')
. (Join-Path $PSScriptRoot 'pattern.ps1')
. (Join-Path $PSScriptRoot 'variants.ps1')
. (Join-Path $PSScriptRoot 'extras.ps1')
$script:HeadCount = 0; $script:OneMoraHits = @(); $script:TameHits = @()
$v = $Variants[$Variant]; if (-not $v) { throw "variant が無い: $Variant" }
$speaker = 3

$rows = Import-Csv $Tsv -Delimiter "`t"
$mf = Get-Content $Manifest -Raw -Encoding utf8 | ConvertFrom-Json
$pcm = [IO.MemoryStream]::new(); $rate = 24000; $prevScene = $null

function Get-Data([byte[]]$b) {
  $o = 12
  while ($o + 8 -le $b.Length) {
    $id = [Text.Encoding]::ASCII.GetString($b, $o, 4); $size = [BitConverter]::ToInt32($b, $o + 4)
    if ($id -eq 'fmt ') { $script:rate = [BitConverter]::ToInt32($b, $o + 12) }
    if ($id -eq 'data') { $len = [math]::Min($size, $b.Length - $o - 8); $d = [byte[]]::new($len); [Array]::Copy($b, $o + 8, $d, 0, $len); return , $d }
    $o += 8 + $size + ($size % 2)
  }
  throw 'data が無い'
}
function Add-Silence([double]$sec) { $n = [int]($sec * $script:rate) * 2; $pcm.Write([byte[]]::new($n), 0, $n) }

foreach ($prop in $mf.PSObject.Properties) {
  if ($prop.Name -notmatch $Keys -or $prop.Name -notmatch '^s(\w+?)-(\d+)\.wav$') { continue }
  $scene = $Matches[1]; $no = $Matches[2]
  $mine = @($rows | Where-Object { $_.'場面' -eq $scene -and $_.'文' -eq $no } | Sort-Object { [int]$_.'句' })
  $enc = [uri]::EscapeDataString($prop.Value.speak)
  $orig = Invoke-RestMethod -Method Post -Uri "$Engine/audio_query?speaker=$speaker&text=$enc"
  foreach ($k in $Preset.Keys) { $orig.$k = $Preset[$k] }
  if ($v.preset) { foreach ($k in $v.preset.Keys) { $orig.$k = $v.preset[$k] } }
  $q = $orig | ConvertTo-Json -Depth 20 | ConvertFrom-Json
  $kanaNow = @($q.accent_phrases | ForEach-Object { ($_.moras | ForEach-Object text) -join '' })
  $kanaTsv = @($mine | ForEach-Object { $_.'かな' })
  if (($kanaNow -join '/') -ne ($kanaTsv -join '/') -and $kanaNow.Count -eq $kanaTsv.Count -and $Variant -ne 'standard') {
    # 台本の読みが TSV を作ったあとで変わった。句の数が同じなら、TSV の型をそのまま当てる (道具と同じ扱い)
    $diff = for ($i = 0; $i -lt $kanaNow.Count; $i++) { if ($kanaNow[$i] -ne $kanaTsv[$i]) { "$($kanaTsv[$i]) → $($kanaNow[$i])" } }
    Write-Warning "$($prop.Name): 読みが TSV と違う ($($diff -join '、'))。TSV の型をそのまま当てた"
    Set-Kansai $q $orig ([string[]]($mine | ForEach-Object { $_.'型' })) $v
    Set-Extras $q $orig $v.x
  } elseif (($kanaNow -join '/') -ne ($kanaTsv -join '/')) {
    Write-Warning "$($prop.Name): 句が TSV と合わない。標準語のまま。今: $($kanaNow -join '/') / TSV: $($kanaTsv -join '/')"
  } elseif ($Variant -ne 'standard') {
    Set-Kansai $q $orig ([string[]]($mine | ForEach-Object { $_.'型' })) $v
    Set-Extras $q $orig $v.x
  }
  $json = $q | ConvertTo-Json -Depth 20
  if ($JsonDir) { [IO.File]::WriteAllText((Join-Path $JsonDir ($prop.Name -replace '\.wav$', ".$Variant.json")), $json, [Text.UTF8Encoding]::new($false)) }
  $wav = (Invoke-WebRequest -Method Post -Uri "$Engine/synthesis?speaker=$speaker" -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($json))).Content
  $data = Get-Data $wav
  if ($null -ne $prevScene) { Add-Silence $(if ($prevScene -ne $scene) { $GapScene } else { $GapSentence }) }
  $pcm.Write($data, 0, $data.Length); $prevScene = $scene
}

# 16bit・モノラルの WAV に書く
$body = $pcm.ToArray(); $hdr = [IO.MemoryStream]::new(); $w = [IO.BinaryWriter]::new($hdr)
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $body.Length)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
$w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]$rate); $w.Write([int]($rate * 2)); $w.Write([int16]2); $w.Write([int16]16)
$w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$body.Length); $w.Write($body); $w.Flush()
[IO.File]::WriteAllBytes($Out, $hdr.ToArray())
"{0}: {1:N1} 秒" -f $Out, ($body.Length / 2 / $rate)
"句の頭を伸ばした句: {0}・1 拍の名詞: {1}・溜め: {2}" -f $script:HeadCount, ($script:OneMoraHits -join " "), ($script:TameHits -join " ")
