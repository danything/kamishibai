# 京阪式の型を当てたあとに足す工夫 (2026-11-23 試作)。$x のキーがあるものだけ当てる
#   head      = 句の頭のモーラを伸ばす倍率 (1.10 など)。内容語で始まる句だけ
#   devoice   = $true: 無声の母音 (大文字) を有声にし、前後の高さでつなぐ
#   onemora   = 倍率: 1 拍の名詞 (絵・木・手・差 など) + 助詞 の、名詞の母音を伸ばす (「絵ぇで」)
#   downstep  = 0〜1: 句の高さが文の最初の句より下がった分を、この割合だけ戻す
#   endx      = $true: 読点の前の「〜て」「〜けど」「〜ね」などを伸ばして下げきらない。文末の「〜か」を少し上げる
#   tame      = 秒: 数字で始まる句の前に、短い間を入れる
$script:FuncPhrases = @('ノ', 'ガ', 'ワ', 'オ', 'ニ', 'モ', 'ト', 'デ', 'カ', 'ヤ', 'ダ', 'ナ', 'ノダ', 'ナノダ', 'ノカ', 'ノワ', 'ノガ', 'ノデ', 'ノニ', 'ノオ', 'ナノ',
  'デス', 'デシタ', 'イル', 'イマス', 'イマシタ', 'イマセン', 'イナイ', 'イテ', 'アル', 'アリマス', 'シマウ', 'オク', 'ミル', 'クダサイ', 'コト', 'ダケ', 'ホド', 'クライ', 'ナド')
$script:OneMora = @('エ', 'キ', 'テ', 'メ', 'ハ', 'ヒ', 'サ', 'ケ', 'ミ', 'ヨ', 'ス', 'ユ', 'ワ')
$script:Voiceless = @('k', 'ky', 's', 'sh', 't', 'ch', 'ts', 'h', 'hy', 'f', 'p', 'py')
$script:NumHead = '^(ヤク|イチ|ニセン|ニヒャク|ニマン|ニジュウ|ニジュウ|サン(?!セ)|ヨン|ゴ(セン|ヒャク|マン|ジュウ)|ロク|ナナ|ハチ|キュウ|キュウ|ジュウ|ヒャク|セン|マン)'

function Get-PhraseKana($ap) { ($ap.moras | ForEach-Object text) -join '' }

function Set-Extras($q, $orig, $x) {
  if (-not $x) { return }
  $aps = $q.accent_phrases; $nP = $aps.Count
  # 3. 下がり方をゆるめる
  if ($x.downstep) {
    $hi0 = ($orig.accent_phrases[0].moras | Where-Object { $_.pitch -gt 0 } | ForEach-Object pitch | Measure-Object -Maximum).Maximum
    for ($j = 1; $j -lt $nP; $j++) {
      $hij = ($orig.accent_phrases[$j].moras | Where-Object { $_.pitch -gt 0 } | ForEach-Object pitch | Measure-Object -Maximum).Maximum
      if (-not $hij -or $hij -ge $hi0) { continue }
      $d = ($hi0 - $hij) * $x.downstep
      foreach ($m in $aps[$j].moras) { if ($m.pitch -gt 0) { $m.pitch += $d } }
    }
  }
  # 1. 無声化を減らす
  if ($x.devoice) {
    foreach ($ap in $aps) {
      $ms = @($ap.moras)
      for ($i = 0; $i -lt $ms.Count; $i++) {
        $m = $ms[$i]
        if ($m.vowel -cmatch '^[AIUEO]$') {
          $m.vowel = $m.vowel.ToLower()
          $pv = @($ms[0..[math]::Max(0, $i - 1)] | Where-Object { $_.pitch -gt 0 } | Select-Object -Last 1)
          $nv = @($ms[[math]::Min($ms.Count - 1, $i + 1)..($ms.Count - 1)] | Where-Object { $_.pitch -gt 0 -and $_ -ne $m } | Select-Object -First 1)
          $ps = @(); if ($i -gt 0 -and $pv) { $ps += $pv[0].pitch }; if ($nv) { $ps += $nv[0].pitch }
          $m.pitch = if ($ps.Count) { ($ps | Measure-Object -Average).Average } else { 5.8 }
          $m.vowel_length = [math]::Max($m.vowel_length, 0.06)
        }
      }
    }
  }
  for ($j = 0; $j -lt $nP; $j++) {
    $ap = $aps[$j]; $k = Get-PhraseKana $ap; $first = $ap.moras[0]
    # 句の頭を伸ばす
    if ($x.head -and $k -notin $script:FuncPhrases -and $ap.moras.Count -ge 2) {
      $prevEndsTe = $j -gt 0 -and (Get-PhraseKana $aps[$j - 1]) -match '[テデ]$'
      if (-not ($prevEndsTe -and $k -match '^(イ|ア|シマ|オ|ミ|ク)')) {   # 「〜て/いる」の「いる」などは付属とみて当てない
        $script:HeadCount++
        $f = $x.head
        if ($first.pitch -gt 0) {
          $first.vowel_length *= $f
          if ($first.consonant -in $script:Voiceless -and $first.consonant_length) { $first.consonant_length *= (1 + ($f - 1) / 2) }
        } elseif ($first.consonant_length) { $first.consonant_length *= $f }
      }
    }
    # 1 拍の名詞を伸ばす
    if ($x.onemora -and $ap.moras.Count -ge 2 -and $first.text -in $script:OneMora -and $k.Substring(1) -in @('ガ', 'オ', 'ワ', 'ニ', 'モ', 'ノ', 'デ', 'ト', 'エ', 'ニワ', 'ニモ', 'デモ', 'デワ', 'カラ', 'マデ', 'ダケ')) {
      $first.vowel_length *= $x.onemora; $script:OneMoraHits += $k
    }
    # 文中・文末の言い方
    if ($x.endx) {
      $isEnd = ($j -eq $nP - 1)
      $lastV = @($ap.moras | Where-Object { $_.pitch -gt 0 }) | Select-Object -Last 1
      if ($lastV -and -not $isEnd -and $null -ne $ap.pause_mora -and $k -match '(テ|デ|ネ|ヨ|カラ|ノデ|ト|シ|タラ|バ)$') {
        $lastV.vowel_length *= 1.25; $lastV.pitch += 0.03
      }
      if ($lastV -and $isEnd -and $k -match 'カ$' -and $ap.moras[-1].pitch -gt 0) {
        $ap.moras[-1].pitch = $ap.moras[[math]::Max(0, $ap.moras.Count - 2)].pitch + 0.08
        $ap.moras[-1].vowel_length *= 1.3
      }
    }
    # 数字の前の溜め
    if ($x.tame -and $j -gt 0 -and $k -match $script:NumHead -and $null -eq $aps[$j - 1].pause_mora -and (Get-PhraseKana $aps[$j - 1]) -notmatch $script:NumHead) {   # 数の続き (約3万 / 5千円) の間には入れない
      $aps[$j - 1].pause_mora = [pscustomobject]@{ text = '、'; consonant = $null; consonant_length = $null; vowel = 'pau'; vowel_length = $x.tame; pitch = 0 }
      $script:TameHits += $k
    }
  }
}
