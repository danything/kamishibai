# 声の設定と、関西の強さ・文末の作り分け
# 声: ずんだもん ノーマル (ID 3)。話速は持ち主が B を聞いたときと同じ 1.15 (台本の「声」の節は 1.0)
$Preset = [ordered]@{ speedScale = 1.15; pitchScale = -0.03; intonationScale = 0.85; pauseLengthScale = 1.2 }

$B = @{ range = 0.52; drop = 0.07; nuc = 1.18; fin = 1.40; finUp = 0.05 }   # kansai-b (2026-11-22 持ち主が「いいかも」)
function New-Variant($su) { $h = $B.Clone(); $h.su = $su; $h }
$Variants = @{
  'standard' = $B
  'b'        = New-Variant $null
  # 文末の「です」「ます」の「す」(京都寄り)。秒は話速を掛ける前の長さ。up は pitch (対数) の上げ幅
  'b2-0'     = New-Variant @{ voiced = $false; cons = 1.6 }               # 「す」は無声のまま。s を長く、前の拍を伸ばして上げる
  'b2-1'     = New-Variant @{ voiced = $true; len = 0.10; up = 0.04 }     # 有声・短め・少し上げる
  'b2-2'     = New-Variant @{ voiced = $true; len = 0.16; up = 0.08 }     # 有声・中くらい
  'b2-3'     = New-Variant @{ voiced = $true; len = 0.24; up = 0.13 }     # 有声・長め・はっきり上げる
}

# 2026-11-23: b2-2 (持ち主が確定) に工夫を 1 つずつ足して比べる。x = extras.ps1 の工夫、preset = 声の設定の上書き
function New-Extra($x, $preset = $null) { $h = $Variants['b2-2'].Clone(); $h.x = $x; $h.preset = $preset; $h }
$Variants['head-a']        = New-Extra @{ head = 1.10 }
$Variants['head-b']        = New-Extra @{ head = 1.20 }
$Variants['head-c']        = New-Extra @{ head = 1.30 }
$Variants['head-c-fast']   = New-Extra @{ head = 1.30 } @{ speedScale = 1.20 }
$Variants['x1-devoice']    = New-Extra @{ devoice = $true }
$Variants['x2-onemora']    = New-Extra @{ onemora = 1.9 }
$Variants['x3-downstep']   = New-Extra @{ downstep = 0.5 }
$Variants['x3-intonation'] = New-Extra @{} @{ intonationScale = 0.95 }
$Variants['x4-endings']    = New-Extra @{ endx = $true }
$Variants['x5-pause']      = New-Extra @{} @{ pauseLengthScale = 1.0 }
$Variants['x5-tame']       = New-Extra @{ tame = 0.10 }
$Variants['all']           = New-Extra @{ head = 1.20; devoice = $true; onemora = 1.9; downstep = 0.5; endx = $true; tame = 0.10 } @{ pauseLengthScale = 1.0 }
# 比較 (2026-11-23): B = 低起式を浅く・だんだん上がる。C = B + スの上げを低起式だけ
$Variants['all-rise']      = $Variants['all'].Clone(); $Variants['all-rise'].rise = 0.15
$Variants['all-rise-su']   = $Variants['all-rise'].Clone(); $Variants['all-rise-su'].suByType = $true
