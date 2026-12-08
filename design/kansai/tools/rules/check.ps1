# 台本 (manifest の kana) の句と、TSV の かな が文ごとに合うか数える
# 道具 (kansai.rs の merge_split) と同じく、VOICEVOX が 1 語を 2 句に分けたとき (ネ/クスコ) は、
# 隣り合う 2 句をつないだものが TSV の句と同じなら 1 句にまとめて比べる。逆に 1 句の頭が TSV の句なら 2 句に分けて比べる
param([string]$Tsv, [string]$Manifest)
$rows = Import-Csv $Tsv -Delimiter "`t" -Encoding utf8
$mf = Get-Content $Manifest -Raw -Encoding utf8 | ConvertFrom-Json
$by = $rows | Group-Object { "s$($_.'場面')-$($_.'文').wav" } -AsHashTable -AsString
function Merge-Split([string[]]$now, [string[]]$tsv) {
  $lst = [Collections.Generic.List[string]]::new([string[]]$now)
  $j = 0
  for ($k = 0; $k -lt $tsv.Count; $k++) {
    if ($j -ge $lst.Count) { break }
    # 逆に、VOICEVOX が 2 語を 1 句にまとめたとき (ヤクニイテンサンリットル → ヤク / ニイテンサンリットル) は、TSV の句の境目で分ける (道具の split_at と同じ。2026-11-28)
    if ($lst[$j] -ne $tsv[$k] -and $lst[$j].Length -gt $tsv[$k].Length -and $lst[$j].StartsWith($tsv[$k])) { $rest = $lst[$j].Substring($tsv[$k].Length); $lst[$j] = $tsv[$k]; $lst.Insert($j + 1, $rest) }
    elseif ($j + 1 -lt $lst.Count -and $lst[$j] -ne $tsv[$k] -and ($lst[$j] + $lst[$j + 1]) -eq $tsv[$k]) { $lst[$j] = $lst[$j] + $lst[$j + 1]; $lst.RemoveAt($j + 1) }
    $j++
  }
  , $lst.ToArray()
}
$n = 0; $bad = @(); $missing = @(); $merged = @()
foreach ($p in $mf.PSObject.Properties) {
  $n++
  $kana = @(($p.Value.kana -replace "'", '' -replace '_', '' -replace '？', '') -split '[/、]' | Where-Object { $_ })
  if (-not $by.ContainsKey($p.Name)) { $missing += $p.Name; continue }
  $mine = @($by[$p.Name] | Sort-Object { [int]$_.'句' } | ForEach-Object { $_.'かな' })
  $m = Merge-Split $kana $mine
  if (($m -join '/') -ne ($kana -join '/')) { $merged += "$($p.Name): $($kana -join '/') → $($m -join '/')" }
  if (($m -join '/') -ne ($mine -join '/')) { $bad += "$($p.Name): 台本 $($m -join '/') / TSV $($mine -join '/')" }
}
$extra = @($by.Keys | Where-Object { -not $mf.PSObject.Properties[$_] })
"文 $n・TSV に無い $($missing.Count)・合わない $($bad.Count)・台本に無い TSV の文 $($extra.Count)・2 句をまとめた/分けた文 $($merged.Count)"
$missing; $bad | Select-Object -First 10; $extra; $merged
