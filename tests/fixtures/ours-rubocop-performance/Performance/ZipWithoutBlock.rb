#---
a.map { |b| [b] }
a.collect { |b| [b] }
a.map { [_1] }
a.map { [it] }
a.map { |b| [c] }
c = 1
a.map { |b| [c] }
a.map { |b| [b, b] }
a.map { |*b| [b] }
a.map { |b, c| [b] }
a.map { |(b)| [b] }
a.map { [_2] }
a.map(1) { |b| [b] }
map { |b| [b] }
a&.map { |b| [b] }
a.map { |b| [[b]] }
a.map { |b| [*b] }
a.map do |b|
  [b]
end
a.flat_map { |b| [b] }
