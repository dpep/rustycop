#---
4.times.map { |a| a }
4.times.collect(&:a)
4.5.times.map { _1 }
a.times.map { it }
a.b.times.map(&b)
a&.times.map { |b| b }
a&.times&.map { |b| b }
a.times&.map { |b| b }
4&.times&.map { |b| b }
times.map { |b| b }
a.times(1).map { |b| b }
a.times.map(1) { |b| b }
a.times.map(1, &b)
a.times.map
a.times { |b| b }.map { |c| c }
'a'.times.map { |b| b }
a.times.map.with_index { |b, c| b }
a::times.map { |b| b }
a.times.map(1)
b.map(a.times) { |c| c }
