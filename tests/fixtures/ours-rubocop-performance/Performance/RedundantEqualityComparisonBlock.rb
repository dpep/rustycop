#---
a.any? { |b| b == c }
a.all? { |b| c == b }
a.one? { |b| c === b }
a.none? { |b| b === c }
a.any? { |b| b.is_a?(C) }
a.any? { |b| c.is_a?(b) }
a.any? { |b| b.kind_of? C }
a.any? { |b| b =~ /c/ }
a.any? { |b| b == b }
a.any? { |b| b == b.c }
a.any? { |b| b == c(b) }
a.any? { |b| b == c(d(b)) }
a.any? { |b| b == c.d(b.e) }
a.any? { |b| b == [b] }
a.any? { |b| b == d.e }
a.any? { |b| d.e == b }
a.any? { |b| b.c == d }
a.any? { |b,| b == c }
a.any? { |(b, d)| b == c }
a.any? { |b, d| b == c }
a.any? { |*b| b == c }
a.any? { |b = 1| b == c }
a.any? { _1 == c }
a.any? { it == c }
a.any? { }
a.any?(1) { |b| b == c }
a&.any? { |b| b == c }
any? { |b| b == 'c' }
a.any? { |b| b != c }
a.any? { |b| b == <<~C }
  c
C
a.any? do |b|
  b == c
end
super.any? { |b| b == nil }
#--- {"config": {"AllowRegexpMatch": false}}
a.any? { |b| b =~ /c/ }
a.any? { |b| b.match?(/c/) }
a.any? { |b| /c/.match?(b) }
a.any? { |b| /c/ =~ b }
a.any? { |b| b.match?(c, 1) }
