# 福盛 (2019)「『大阪方言 2000 文』のアクセント」の語の一覧 (pdftotext -layout の出力) から、語 → 型 の辞書を作る
param([string]$Txt, [string]$Out)
. (Join-Path $PSScriptRoot 'kana.ps1')
$lines = [IO.File]::ReadAllLines($Txt, [Text.Encoding]::UTF8)
$re = [regex]'([ぁ-ゖァ-ヺー]+)((?:\([^)]*\))?(?:\[[^\]]*\])?)\s+([HL][0-9]+(?:\+F)?(?:[+→]↑?[HL][0-9]+(?:\+F)?)*)'
$dict = [ordered]@{}
$n = 0
# 語の一覧は 3 節の活用の表のあと (「あ」の段から)
$start = [array]::FindIndex($lines, [Predicate[string]] { param($l) $l -match '^ああ\[副\]' })
for ($i = $start; $i -lt $lines.Count; $i++) {
  foreach ($m in $re.Matches($lines[$i])) {
    $w = $m.Groups[1].Value; $note = $m.Groups[2].Value; $t = $m.Groups[3].Value -replace '\+F', ''
    if ($t -match '→') { $t = ($t -split '→')[-1] }
    if ($t -match '\+') { continue }           # 2 つの句に分かれるもの (L0+H0 など) は使わない
    $keys = @(ConvertTo-Pron $w)
    $k2 = ConvertTo-Kata $w; if ($k2 -match 'ウ$') { $keys += ((ConvertTo-Pron $k2.Substring(0, $k2.Length - 1)) + 'ウ') }
    foreach ($suf in @(@('ハ', 'ワ'), @('ヘ', 'エ'))) { if ($keys[0] -match "$($suf[0])$") { $keys += ($keys[0] -replace "$($suf[0])$", $suf[1]) } }
    foreach ($k in $keys | Select-Object -Unique) {
      if (-not $dict.Contains($k)) { $dict[$k] = [pscustomobject]@{ key = $k; type = $t; src = "$w$note $($m.Groups[3].Value)" }; $n++ }
    }
  }
}
$dict.Values | Export-Csv -Encoding utf8 -Delimiter "`t" $Out
"entries: $n"
