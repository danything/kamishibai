# 台本の読み上げ (build の manifest.json の speak と kana) から、句ごとの京阪式の型の下書き (TSV) を作る
param(
  [string]$Manifest,        # delica\build\01\voice\raw\manifest.json
  [string]$Out,             # design\kansai\01.tsv
  [string]$Dict,            # fukumori.tsv (dict.ps1 で作る)
  [string]$Manual           # manual.tsv (手で足した語)
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'kana.ps1')
. (Join-Path $PSScriptRoot 'pattern.ps1')

$fk = @{}; foreach ($r in (Import-Csv $Dict -Delimiter "`t")) { $fk[$r.key] = $r }
$man = @{}; foreach ($r in (Import-Csv $Manual -Delimiter "`t")) { $man[$r.key] = $r }

# 句の終わりに付く助詞・助動詞 (発音どおり)。長いものから試す
$particles = @('ナノデ', 'ナノニ', 'デシタ', 'ダッタ', 'カラワ', 'マデワ', 'ニワ', 'デワ', 'トワ', 'ニモ', 'デモ', 'トモ', 'カラ', 'マデ', 'ヨリ', 'ダケ', 'ナラ', 'ノデ', 'ノニ', 'デス', 'ナノ',
  'ワ', 'ガ', 'オ', 'ニ', 'デ', 'ト', 'モ', 'ノ', 'エ', 'ヤ', 'カ', 'ダ', 'ナ') | Sort-Object Length -Descending
$iToU = @{ 'キ' = 'ク'; 'シ' = 'ス'; 'チ' = 'ツ'; 'ニ' = 'ヌ'; 'ビ' = 'ブ'; 'ミ' = 'ム'; 'リ' = 'ル'; 'ギ' = 'グ'; 'イ' = 'ウ' }

function Find-Word([string]$k) {
  if ($man.ContainsKey($k)) { return [pscustomobject]@{ type = $man[$k].type; conf = $man[$k].conf; why = "手の辞書: $($man[$k].note)" } }
  if ($fk.ContainsKey($k)) { return [pscustomobject]@{ type = $fk[$k].type; conf = '資料'; why = "福盛 2019: $($fk[$k].src)" } }
  return $null
}

# 語の型 + 後ろの助詞 → 句の型 (福盛 2019 の例からの規則)
function Join-Particle([string]$t, [int]$wlen, [string]$rest) {
  $reg = $t.Substring(0, 1); $k = [int]$t.Substring(1)
  if ($rest -eq '') { return $t }
  if ($rest.StartsWith('デモ') -and $k -eq 0) { return "$reg$($wlen + 1)" }         # いつでも L3・そうでも H3
  if ($k -ne 0) { return $t }                                                       # 下がり目のある語は、そのまま
  if ($reg -eq 'H') { return 'H0' }                                                 # けんざいです H0・おとうとです H0
  if ($rest -in @('デス', 'デシタ', 'ダ', 'ダッタ')) { return 'L0' }                # いつです L0・おかげです L0
  return "L$wlen"                                                                   # あさは L2・ここが L2
}

function Get-Draft([string]$p, [int]$tokyoAcc) {
  $m = Split-Mora $p; $n = $m.Count
  # 1. 句がそのまま辞書にある
  $hit = Find-Word $p
  if ($hit) { return [pscustomobject]@{ type = $hit.type; conf = $hit.conf; why = $hit.why } }
  # 2a. 動詞の終止形 + なら・から・けど・と (福盛 2019 の活用の表: なら -3・けど -3。するから H2・するか H2)
  if ($p -match '^(.+[ウクグスツヌブムル])(ナラ|カラ|ケド|ケレド|カ)$') {
    $w = $Matches[1]; $e = $Matches[2]; $hit = Find-Word $w
    if ($hit -and $hit.type -match '^[HL]0$') {
      $k = $n - 2; if ($e -eq 'カ') { $k = $n - 1 }
      return [pscustomobject]@{ type = "$($hit.type.Substring(0,1))$k"; conf = '規則'; why = "$($hit.why) の活用 (なら・けど -3。から・か は するから H2・するか H2 にならう)" }
    }
  }
  # 2b. 〜ない・〜なかった (活用の表: ない -3・なかった -4)
  if ($p -match '^(.+?)(ナイ|ナカッタ)(.*)$' -and ($Matches[3] -eq '' -or $Matches[3] -in $particles)) {
    $v = $Matches[1]; $e = $Matches[2]; $r = $Matches[3]; $vm = Split-Mora $v
    $aToU = @{ 'カ' = 'ク'; 'ガ' = 'グ'; 'サ' = 'ス'; 'タ' = 'ツ'; 'ナ' = 'ヌ'; 'バ' = 'ブ'; 'マ' = 'ム'; 'ラ' = 'ル'; 'ワ' = 'ウ' }
    $cands = @("$($v)ル"); if ($v -eq 'シ') { $cands = @('スル') } elseif ($v -eq 'コ') { $cands = @('クル') }
    if ($aToU.ContainsKey($vm[-1])) { $cands += (($vm[0..($vm.Count - 2)] -join '') + $aToU[$vm[-1]]) }
    foreach ($c in $cands) {
      $hit = Find-Word $c
      if ($hit -and $hit.type -match '^[HL]0$') {
        $len = $vm.Count + (Split-Mora $e).Count
        $k = if ($e -eq 'ナイ') { $len - 2 } else { $len - 3 }
        return [pscustomobject]@{ type = "$($hit.type.Substring(0,1))$k"; conf = '規則'; why = "$($hit.why) の活用 (ない -3・なかった -4)$(if ($r) { " + 「$r」" })" }
      }
    }
  }
  # 2. 語 + 助詞
  foreach ($r in $particles) {
    if ($p.Length -gt $r.Length -and $p.EndsWith($r)) {
      $w = $p.Substring(0, $p.Length - $r.Length)
      if ((Split-Mora $w).Count -lt 2) { continue }
      $hit = Find-Word $w
      if ($hit) {
        $t = Join-Particle $hit.type (Split-Mora $w).Count $r
        $conf = if ($hit.conf -eq '資料') { '規則' } else { $hit.conf }
        return [pscustomobject]@{ type = $t; conf = $conf; why = "$($hit.why) + 「$r」" }
      }
    }
  }
  # 3. 〜ます・〜ました (福盛 2019 の活用の表: ます 0・ました -3・ません 0・ましょう -2)
  if ($p -match '^(.+?)(マス|マスガ|マスカ|マスネ|マセン|マセンガ|マシタ|マシタガ|マシテ|マショオ)$') {
    $s = $Matches[1]; $end = $Matches[2]; $sm = Split-Mora $s
    $cands = @("$($s)マス", "$($s)ル", "$($s)タ", "$($s)テ", "$($s)ナイ", "$($s)ヘン", "$($s)マシタ")
    $last = $sm[-1]; if ($iToU.ContainsKey($last)) { $cands += (($sm[0..($sm.Count - 2)] -join '') + $iToU[$last]) }
    $hit = $null; foreach ($c in $cands) { $hit = Find-Word $c; if ($hit) { break } }
    $reg = if ($hit) { $hit.type.Substring(0, 1) } else { 'H' }
    $k = switch -regex ($end) { '^マシ[タテ]' { $sm.Count + 1 } '^マショオ' { $sm.Count + 2 } default { 0 } }
    if ($hit) { return [pscustomobject]@{ type = "$reg$k"; conf = '規則'; why = "$($hit.why) の活用 (ます 0・ました -3・ましょう -2)" } }
    return [pscustomobject]@{ type = "$reg$k"; conf = '推測'; why = "動詞が資料に無い。高起とみた。活用は ます 0・ました -3" }
  }
  # 4. 資料に無い: 東京の型から推す (助詞を外して、語の東京の型を見る)
  $w = $p; $r = ''
  foreach ($x in ($particles | Where-Object { $_ -notin @('カ', 'ヤ', 'ダ', 'ナ', 'エ', 'ナノ') })) { if ($p.Length -gt $x.Length -and $p.EndsWith($x)) { $w = $p.Substring(0, $p.Length - $x.Length); $r = $x; break } }
  $wl = (Split-Mora $w).Count
  if ($tokyoAcc -gt $wl -or $tokyoAcc -eq $n) { $t = 'H0'; $why = '東京で平板 → 高起の平板 (1 類の対応)' }
  elseif ($wl -eq 2 -and $tokyoAcc -eq 2) { $t = 'H1'; $why = '東京で尾高の 2 拍 → H1 (2・3 類の対応)' }
  elseif ($wl -eq 2 -and $tokyoAcc -eq 1) { $t = 'L0'; $why = '東京で頭高の 2 拍 → L0 (4・5 類の対応。漢語・外来語なら H1 かも)' }
  else { $t = "H$tokyoAcc"; $why = "東京の下がり目 ($tokyoAcc) をそのまま高起で" }
  $t = Join-Particle $t $wl $r
  return [pscustomobject]@{ type = $t; conf = '推測'; why = $why }
}

$mf = Get-Content $Manifest -Raw -Encoding utf8 | ConvertFrom-Json
$rows = [Collections.Generic.List[object]]::new()
foreach ($prop in $mf.PSObject.Properties) {
  if ($prop.Name -notmatch '^s(\w+?)-(\d+)\.wav$') { continue }
  $scene = $Matches[1]; $no = $Matches[2]
  $phr = $prop.Value.kana -split '[/、]'
  for ($i = 0; $i -lt $phr.Count; $i++) {
    $raw = $phr[$i]
    $clean = $raw -replace '[_？?]', ''
    $acc = $clean.IndexOf("'"); $p = $clean -replace "'", ''
    $tokyoAcc = if ($acc -lt 0) { 0 } else { (Split-Mora $clean.Substring(0, $acc)).Count }
    $d = Get-Draft $p $tokyoAcc
    $nm = (Split-Mora $p).Count
    $rows.Add([pscustomobject]@{
        '場面' = $scene; '文' = $no; '句' = $i + 1; 'かな' = $p; '型' = $d.type
        '高低' = ((Get-Pattern $d.type $nm) | ForEach-Object { $_ } | ForEach-Object { if ($_ -eq 'H') { '高' } else { '低' } }) -join ''
        '確からしさ' = $d.conf; '根拠' = $d.why; '東京' = ($raw -replace '_', '')
        '文の全文' = $(if ($i -eq 0) { $prop.Value.speak } else { '' })
      })
  }
}
$rows | Export-Csv -Encoding utf8 -Delimiter "`t" -UseQuotes AsNeeded $Out
$rows | Group-Object '確からしさ' | Select-Object Name, Count
"句: $($rows.Count)・文: $(@($rows | Where-Object { $_.'句' -eq 1 }).Count)"
