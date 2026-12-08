# 京阪式の型 (福盛 2019 の表記) → モーラごとの高低、と AudioQuery への当て方
# 型: 先頭の H = 高く始まる (高起式)・L = 低く始まる (低起式)。数字 = その拍のあとで下がる。0 = 下がらない
#   H0 = 高高高…  H2 = 高高低低…  L0 = 低低…高 (最後だけ高)  L3 = 低低高低…
# 返す記号: H = 高・L = 低起の低い所・D = 下がり目のあとの低い所
function Get-Pattern([string]$t, [int]$n) {
  $reg = $t.Substring(0, 1); $k = [int]$t.Substring(1)
  $p = @()
  for ($i = 1; $i -le $n; $i++) {
    if ($reg -eq 'H') {
      if ($k -eq 0 -or $i -le $k) { $p += 'H' } else { $p += 'D' }
    } else {
      if ($k -eq 0 -or $k -gt $n) { $p += $(if ($i -eq $n) { 'H' } else { 'L' }) }
      elseif ($i -lt $k) { $p += 'L' } elseif ($i -eq $k) { $p += 'H' } else { $p += 'D' }
    }
  }
  return , $p
}

# $v: 強さ (range・drop・nuc・fin・finUp) と、文末の「す」の扱い (su = $null | @{ voiced; len; up; cons })
# $types: 句ごとの型の配列。$orig: 標準語のままの AudioQuery (高さの基準)
function Set-Kansai($q, $orig, [string[]]$types, $v) {
  $nP = $q.accent_phrases.Count
  for ($j = 0; $j -lt $nP; $j++) {
    $ap = $q.accent_phrases[$j]; $op = $orig.accent_phrases[$j]
    $voiced = @($op.moras | Where-Object { $_.pitch -gt 0 } | ForEach-Object { $_.pitch })
    if ($voiced.Count -eq 0) { continue }
    $hi = ($voiced | Measure-Object -Maximum).Maximum
    $lo = $hi - $v.range
    $pat = Get-Pattern $types[$j] $ap.moras.Count
    $lowRun = 0
    $nLow = @($pat | Where-Object { $_ -eq 'L' }).Count
    for ($i = 0; $i -lt $ap.moras.Count; $i++) {
      $m = $ap.moras[$i]; $s = $pat[$i]
      if ($m.pitch -gt 0) {
        switch ($s) {
          'H' { $m.pitch = $hi - 0.012 * $i }                           # 高い所が続くときは、わずかに下がっていく
          'L' {
            if ($v.rise) {
              # 比較 B/C: 浅く (頭 = 高 − rise)、頭からだんだん上がる。頭で少し急、中は緩やか、核の手前で残りを一気に (中井 2010)
              $f = if ($lowRun -eq 0) { 0.0 } elseif ($nLow -le 2) { 0.4 } else { 0.3 + 0.2 * ($lowRun - 1) / ($nLow - 2) }
              $m.pitch = ($hi - $v.rise) + $v.rise * $f
            } else { $m.pitch = $lo + 0.03 * $lowRun }                   # 低起式の低い所は少しずつ上がる
            $lowRun++
          }
          'D' { $m.pitch = [math]::Max(5.30, $lo - $v.drop) }            # 下がり目のあと。5.30 より下は声がつぶれやすい
        }
        if ($s -eq 'H' -and $i + 1 -lt $pat.Count -and $pat[$i + 1] -eq 'D') { $m.vowel_length *= $v.nuc }   # 下がり目の拍を少し長く
      }
    }
    $isEnd = ($j -eq $nP - 1)
    $isCont = (-not $isEnd) -and $null -ne $ap.pause_mora -and (($ap.moras | ForEach-Object text) -join '') -match '(ガ|ケド)$'
    if (-not ($isEnd -or $isCont)) { continue }
    $last = $ap.moras[$ap.moras.Count - 1]
    $prevV = @($ap.moras | Where-Object { $_.pitch -gt 0 })
    if ($prevV.Count -eq 0) { continue }
    $lastV = $prevV[-1]
    $endsSu = $isEnd -and $last.text -eq 'ス' -and $ap.moras.Count -ge 2 -and $ap.moras[$ap.moras.Count - 2].text -in @('マ', 'デ')
    if ($endsSu -and $v.su) {
      # 京都寄りの文末: 「です」「ます」の「す」を伸ばして少し上げる
      $before = $ap.moras[$ap.moras.Count - 2]
      $before.vowel_length *= 1.15
      if ($v.su.voiced) {
        $last.vowel = 'u'
        $last.vowel_length = $v.su.len
        $last.pitch = $before.pitch + $v.su.up
        # 比較 C: 上げは、低起式でスが型の「高」に当たるときだけ。高起式は前の拍と同じ高さ
        if ($v.suByType -and -not ($types[$j].StartsWith('L') -and $pat[$ap.moras.Count - 1] -eq 'H')) { $last.pitch = $before.pitch }
      } else {
        $last.consonant_length *= $v.su.cons
        $before.vowel_length *= ($v.fin / 1.15)
        $before.pitch += $v.finUp
      }
    } else {
      # 東京式のように下げきらず、最後の有声の拍を伸ばして少し上げる
      $lastV.vowel_length *= $v.fin
      $idx = [array]::IndexOf(@($ap.moras), $lastV)
      if ($pat[$idx] -ne 'D') { $lastV.pitch += $v.finUp }
    }
  }
}
