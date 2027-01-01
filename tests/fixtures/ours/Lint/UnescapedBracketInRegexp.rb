#---
/a]#{b}]é]/
/[]a]]/
/]/
#---
Regexp.new('a]')
Regexp.new("é]")
Regexp.new("\n]")
::Regexp.compile(%q(a]), "#{b}")
foo.new(Regexp.new('a]'))
