# かなの正規化とモーラ分け (draft.ps1 と kansai.ps1 から . で読み込む)
$script:Small = 'ァィゥェォャュョヮ'
$script:VowelOf = @{}
$rows = @{
  'a' = 'アカガサザタダナハバパマヤラワャァ'
  'i' = 'イキギシジチヂニヒビピミリィ'
  'u' = 'ウクグスズツヅヌフブプムユルュゥヴ'
  'e' = 'エケゲセゼテデネヘベペメレェ'
  'o' = 'オコゴソゾトドノホボポモヨロヲョォ'
}
foreach ($k in $rows.Keys) { foreach ($c in $rows[$k].ToCharArray()) { $script:VowelOf[[string]$c] = $k } }
$script:LongOf = @{ a = 'ア'; i = 'イ'; u = 'ウ'; e = 'エ'; o = 'オ' }

function ConvertTo-Kata([string]$s) {
  $b = [Text.StringBuilder]::new()
  foreach ($ch in $s.ToCharArray()) {
    $c = [int]$ch
    if ($c -ge 0x3041 -and $c -le 0x3096) { [void]$b.Append([char]($c + 0x60)) } else { [void]$b.Append($ch) }
  }
  $b.ToString()
}

function Split-Mora([string]$s) {
  $out = [Collections.Generic.List[string]]::new()
  foreach ($ch in $s.ToCharArray()) {
    $c = [string]$ch
    if ($script:Small.Contains($c) -and $out.Count -gt 0) { $out[$out.Count - 1] += $c } else { $out.Add($c) }
  }
  , $out.ToArray()
}

function Get-Vowel([string]$mora) {
  $last = $mora.Substring($mora.Length - 1)
  return $script:VowelOf[$last]
}

# 発音どおりのカタカナにする (VOICEVOX の kana にそろえる)
function ConvertTo-Pron([string]$s) {
  $k = ConvertTo-Kata $s
  $k = $k -replace 'ヲ', 'オ' -replace 'ヅ', 'ズ' -replace 'ヂ', 'ジ'
  $m = Split-Mora $k
  $res = @()
  for ($i = 0; $i -lt $m.Count; $i++) {
    $x = $m[$i]
    $pv = if ($i -gt 0) { Get-Vowel $res[$i - 1] } else { $null }
    if ($x -eq 'ー' -and $pv) { $x = $script:LongOf[$pv] }
    elseif ($x -eq 'ウ' -and $pv -eq 'o') { $x = 'オ' }
    elseif ($x -eq 'イ' -and $pv -eq 'e') { $x = 'エ' }
    $res += $x
  }
  ($res -join '')
}
