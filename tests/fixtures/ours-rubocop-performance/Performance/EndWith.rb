#---
a =~ /b\z/
a.match(/b\z/)
a.match?(/b\z/)
a&.match?(/b\z/)
/b\z/ =~ a
/b\z/.match(a)
/b\z/.match?(a)
/b\z/&.match?(a)
/b\z/ === a
a !~ /b\z/
a =~ /b$/
a =~ /b\Z/
a =~ /\.b\z/i
a.match(/b\z/, 1)
a.match /b\z/
/b\z/ =~ /c\z/
match(/b\z/)
a.b c =~ /\n'"\z/
#--- {"config": {"SafeMultiline": false}}
a =~ /b$/
/b$/.match? a
