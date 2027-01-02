#---
a =~ /b/
a !~ /b/
a.match(/b/)
a.match?(/b/)
a&.match?(/b/)
/b/ =~ a
/b/ !~ a
/b/ === a
/b/.match(a)
/b/.match?(a)
/b/&.match?(a)
a === /b/
a =~ /b/i
a =~ /b+/
a =~ /\Ab/
a =~ //
a =~ /\n\//
a =~ /b c-d, "e'/
a.match(/b/, 1)
/b/.match? a
/b/ =~ /c/
match?(/b/)
!a.match?(/b/)
a =~ /\//
a =~ %r{b/c}
