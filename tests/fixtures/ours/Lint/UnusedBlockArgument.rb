#---
# Corrections of each kind.
a { |b, c = 1, *d, e:, f: 2, **g, &h| 1 }
a { |b,
     &h| b }
#---
a do |b, c|
  c
end
-> (b, &c) { 1 }
define_method(:a) { |b, *c| 1 }
a { |(b, c)| b }
a { |b; c| b }
#---
a { |b, *
  c| b }
