#!/usr/bin/perl
# SPDX-License-Identifier: MIT
# Check: does every quoted fragment in this topic's docs occur in a saved source?
# Takes "..." quotes from the .md files, splits them at ellipses and brackets, normalises (case, punctuation, space)
# and looks each fragment of >= 4 words up in all saved text. Usage: check_quotes.pl DOCDIR SRCDIR...
use strict; use warnings; use File::Find;
sub norm { my $s = shift; $s =~ s/\\u[0-9a-f]{4}/ /g; $s =~ s/\\n/ /g; $s =~ s/&#?\w+;/ /g; $s =~ s/<[^>]{0,2000}>/ /g; $s =~ s/-[ \t]*\n\s*//g; $s = lc $s; $s =~ s/[^a-z0-9]+//g; $s }
my ($doc, @src) = @ARGV; my $blob = "";
find({ no_chdir => 1, wanted => sub { return unless /\.(txt|html|json|jsonl|tsv|srt|md|xml|hh|cc|h)$/ && -f && -s _ < 3e7; open my $f, "<", $_ or return; local $/; my $t = <$f>; $t =~ s/^\d+\s*$|^.*-->.*$//gm if /srt$/; $blob .= norm($t) . "|" } }, @src);
printf "source characters %d\n", length $blob; my ($tot, $bad) = (0, 0);
for my $p (sort glob "$doc/*.md") { next if $p =~ /examination/; open my $f, "<", $p; local $/; my $t = <$f>; my ($b) = $p =~ m{([^/]+)$};
  while ($t =~ /(?<![^\s(\[|=:])"(?=[^\s"])((?:[^\n]|\n(?!\n)){1,700}?)(?<=\S)"(?=[\s)\].,;:|]|$)/g) { my ($s, $a) = ($1, $-[0]);
    for my $q (split /\x{2026}|\xe2\x80\xa6|\.\.\.|\[[^\]]*\]|\*\*/, $s) { my @w = $q =~ /\w+/g; next if @w < 4; $tot++; my $n = norm($q);
      if (index($blob, $n) < 0) { $bad++; my $l = 1 + (substr($t, 0, $a) =~ tr/\n//); $q =~ s/\s+/ /g; print "$b:$l  $q\n" } } } }
print "fragments $tot, not found $bad\n";
