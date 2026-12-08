use strict; use warnings; use utf8; use open qw(:std :encoding(UTF-8));
# 使い方: tsvmerge.pl old.tsv draft.tsv out.tsv
# 新しい TSV の文 (draft = 新しい manifest から draft.ps1 で作った下書き) ごとに:
#  1. 前の TSV に同じ全文の文があり、句のかなが同じなら、その行 (持ち主の耳・資料・規則の型) をそのまま使う
#  2. 無ければ下書きの行。ただし句のかなが前の TSV のほかの文 (推測でない行) にあれば、その型を使う (類推)
my ($oldf, $draftf, $outf) = @ARGV;
sub rd { my $f = shift; open my $h, '<:encoding(UTF-8)', $f or die "$f"; my @l = <$h>; close $h; chomp @l; s/\r$// for @l; $l[0] =~ s/^\x{feff}//; my @head = split /\t/, shift @l; my @rows; for (@l) { next unless /\S/; my @c = split /\t/, $_, -1; my %r; @r{@head} = map { my $x = $_ // ''; $x =~ s/^"(.*)"$/$1/; $x =~ s/""/"/g; $x } @c; push @rows, \%r } (\@head, \@rows) }
my ($head, $old) = rd($oldf);
my (undef, $draft) = rd($draftf);
# 前の TSV: 文ごと
my (%osent, @okeys);
for my $r (@$old) { my $k = "$r->{'場面'}-$r->{'文'}"; push @okeys, $k unless $osent{$k}; push @{$osent{$k}}, $r }
my %ofull; for my $k (@okeys) { my $f = $osent{$k}[0]{'文の全文'}; $ofull{$f} //= $k if $f ne '' }
my %ophr; for my $r (@$old) { next if $r->{'確からしさ'} =~ /^推測/; $ophr{$r->{'かな'}} //= $r }
# 下書き: 文ごと
my (%dsent, @dkeys);
for my $r (@$draft) { my $k = sprintf('%s-%s', $r->{'場面'}, $r->{'文'}); push @dkeys, $k unless $dsent{$k}; push @{$dsent{$k}}, $r }
my @out; my %stat;
for my $k (@dkeys) {
  my $d = $dsent{$k}; my $full = $d->[0]{'文の全文'};
  my $dk = join '', map { $_->{'かな'} } @$d;
  my $ok = $ofull{$full};
  if ($ok) {
    my $o = $osent{$ok};
    my $okana = join '', map { $_->{'かな'} } @$o;
    if ($okana eq $dk || @$o == @$d) {
      for my $r (@$o) { my %n = %$r; ($n{'場面'}, $n{'文'}) = ($d->[0]{'場面'}, $d->[0]{'文'}); push @out, \%n }
      $out[-@$o]{'文の全文'} = $full;
      $stat{'前の文のまま'}++; next;
    }
  }
  for my $r (@$d) {
    my %n = %$r;
    if (my $o = $ophr{$n{'かな'}}) {
      $n{'型'} = $o->{'型'}; $n{'高低'} = $o->{'高低'}; $n{'確からしさ'} = '類推';
      $n{'根拠'} = "2026-11-30 掛け合いの台本で新しい文。ほかの文の $n{'かな'} と同じ ($o->{'場面'}-$o->{'文'} の型・$o->{'確からしさ'})";
      $stat{'新しい文・句は類推'}++;
    } else {
      $n{'根拠'} = "2026-11-30 掛け合いの台本で新しい文 (下書き)。$n{'根拠'}";
      $stat{'新しい文・句は推測'}++;
    }
    push @out, \%n;
  }
  $stat{'新しい文'}++;
}
open my $h, '>:encoding(UTF-8)', $outf or die;
print $h join("\t", @$head), "\n";
for my $r (@out) { print $h join("\t", map { $r->{$_} // '' } @$head), "\n" }
close $h;
print "$_: $stat{$_}\n" for sort keys %stat;
