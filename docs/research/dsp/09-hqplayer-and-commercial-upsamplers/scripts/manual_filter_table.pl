#!/usr/bin/perl
# SPDX-License-Identifier: MIT
# The filter table of the Desktop 6.3.0 manual, cut into columns by word position, and compared column by
# column (letters, digits and ½ only) with the Embedded 6.2.1 help table. Input: pdftotext -bbox -f 27 -l 38 MANUAL.pdf OUT.html
# Usage: manual_filter_table.pl OUT.html filters-6.2.1.tsv > filters-6.3.0.tsv
# Output columns: name, description, focus and quality, genre, ratio, flag. Differences go to stderr ("6.2.1 => 6.3.0").
use strict; use warnings; use utf8; binmode STDOUT, ":utf8"; binmode STDERR, ":utf8";
open my $f, "<:utf8", $ARGV[0] or die; my ($p, %l) = (0);
while (<$f>) { $p++ if /<page/; next unless /xMin="([\d.]+)" yMin="([\d.]+)".*?>([^<]*)<\/word>/; my ($x, $y, $t) = ($1, $2, $3);
  $t =~ s/&quot;/"/g; $t =~ s/&gt;/>/g; $t =~ s/&lt;/</g; $t =~ s/&amp;/&/g; push @{$l{$p}}, [$x, $y, $t] }
my ($on, @r) = (0); my @cx = (0, 160, 352, 400, 470, 514, 999);
for my $pg (sort { $a <=> $b } keys %l) { my @lines;
  for (sort { $a->[1] <=> $b->[1] || $a->[0] <=> $b->[0] } @{$l{$pg}}) {
    if (@lines && abs($lines[-1][0] - $_->[1]) < 4) { push @{$lines[-1][1]}, $_ } else { push @lines, [$_->[1], [$_]] } }
  for (@lines) { my @x = sort { $a->[0] <=> $b->[0] } @{$_->[1]}; my $s = join " ", map { $_->[2] } @x;
    next if $s =~ /^Copyright|^\d+ \/ 66/; if ($s =~ /^Filter Description Special/) { $on = 1; next }
    next if $s =~ /^(focus, od|Quality|od|focus,)$/; $on = 0 if $s =~ /^4\.7\.? Advanced/; next unless $on;
    my @c = ("") x 6; for my $q (@x) { my ($i) = grep { $q->[0] >= $cx[$_] && $q->[0] < $cx[$_ + 1] } 0 .. 5; $c[$i] .= ($c[$i] eq "" ? "" : " ") . $q->[2] }
    if (!@r || $c[5] =~ /^(Y|N|½)$/ || $c[0] eq "*-2s") { push @r, [@c]; next }
    for my $i (0 .. 5) { next if $c[$i] eq ""; $r[-1][$i] .= ($r[-1][$i] =~ /-$/ || $r[-1][$i] eq "" ? "" : " ") . $c[$i] } } }
for (@r) { $_->[0] =~ s/\s+//g; $_->[2] =~ s/ransien? ?ts|ransie nts/ransients/; $_->[4] =~ s/2 x/2x/; print join("\t", @$_), "\n" }
exit unless $ARGV[1]; my (%d, %seen); open my $g, "<:utf8", $ARGV[1] or die;
while (<$g>) { chomp; my @c = split /\t/, $_, -1; $c[0] =~ s/ better .*//; $d{$c[0]} = [@c] }
sub norm { my $t = lc(shift // ""); $t =~ s/[^a-z0-9½:]//g; $t }
for (@r) { my $k = $_->[0]; $k =~ s/shrt/short/; my $o = $d{$k}; if (!$o) { print STDERR "only in the manual's table: $_->[0]\n"; next } $seen{$k} = 1;
  my ($q) = $_->[2] =~ /(\d\/5)/; my $fo = $_->[2]; $fo =~ s/\s*\d\/5\s*//; my @a = ($q, $fo, @$_[3 .. 5]); my @m;
  for my $i (0 .. 4) { push @m, "$o->[$i + 1] => " . ($a[$i] // "") if norm($a[$i]) ne norm($o->[$i + 1]) }
  push @m, "text" if norm($_->[1]) ne norm($o->[6]); print STDERR "$_->[0]: ", join("; ", @m), "\n" if @m }
$seen{$_} or print STDERR "only in 6.2.1: $_\n" for sort keys %d;
