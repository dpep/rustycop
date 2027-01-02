#---
a =~ /\Ab/
a.match(/\Ab/)
a.match?(/\Ab/)
a&.match?(/\Ab/)
/\Ab/ =~ a
/\Ab/.match(a)
/\Ab/.match?(a)
/\Ab/ === a
a !~ /\Ab/
a =~ /^b/
a =~ /\A\//
a =~ /\Ab/x
a =~ /\Ab\z/
a.match(/\Ab/, 1)
match?(/\Ab/)
if a.b =~ /\A"'/ then c end
#--- {"config": {"SafeMultiline": false}}
a =~ /^b/
/^b/.match? a
