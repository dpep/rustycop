#---
a.map { |b| b }.flatten(1)
a.collect { |b| b }.flatten!(1)
a.map(&:b).flatten(1)
a.map { |b| b }.flatten
a.map { |b| b }.flatten(2)
a.map { |b| b }.flatten(1.0)
a.map { |b| b }.flatten(1, 2)
a.map { _1 }.flatten(1)
a.map.flatten(1)
a.map(1, &b).flatten(1)
a.map(1) { |b| b }.flatten(1)
a&.map { |b| b }&.flatten(1)
map { |b| b }.flatten(1)
a.map do |b|
  b
end.flatten(1)
a
  .map { |b| b } # c
  .flatten(1)
#--- {"config": {"EnabledForFlattenWithoutParams": true}}
a.map { |b| b }.flatten
a.map { |b| b }.flatten(1)
a.map { |b| b }.flatten(2)
a.map { |b| b }.flatten(nil)
a.map { |b| b }.flatten(c)
a.map { |b| b }.flatten(c.d)
a.map(&:b).flatten!
a.map(&:b).flatten([])
#---
a.map(&:b).flatten(1r)
a.map(&:b).flatten(1.0r)
a.map(&:b).flatten(2r)
